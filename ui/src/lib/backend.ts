import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { signal } from 'signalium';

import { DraftToolApi } from './draft-tool-api';
import { m } from './paraglide/messages.js';
import type { BoughtPlan } from './plan';
import { subscribe } from './subscriptions';
import { TauriToolApi } from './tauri-tool-api';
import type { VoiceSession } from './voice/voice';

const TOOL_SCHEME = 'tool';
const BLOBS_SCHEME = 'blobs';

/** A shared tool, checked: waiting for the person to agree to install it,
 * or installed before. */
export type Checked =
	| {
			kind: 'pending';
			pendingId: string;
			name: string;
			icon: number[];
			iconType: string;
	  }
	| { kind: 'alreadyInstalled'; toolId: string };

/** An installed tool as its manifest shows it; `iconUrl` is missing when
 * its files no longer make a tool. */
export interface Tool {
	id: string;
	name: string;
	iconUrl?: string;
}

export interface ToolOp {
	hash: string;
	author: string;
	timestamp: number;
	type: string;
	payload: unknown;
	/** The hash of the rules it was written under: earlier ones are the
	 * folder names in the tool's `history/`. */
	rules: string;
}

/** Everything one author published in a topic, oldest first. */
export interface ToolLog {
	author: string;
	ops: ToolOp[];
}

/** A short-lived message: it reaches only whoever has the tool open, and is
 * never stored. */
export interface EphemeralMessage {
	topicId: string;
	author: string;
	timestamp: number;
	type: string;
	payload: unknown;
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
	/** Calls `onMessage` with each short-lived message the tool receives, in
	 * any topic, and returns a function that stops it. */
	onEphemeral(onMessage: (message: EphemeralMessage) => void): () => void;
}

/** What became of an edit: the author's is the tool's newest version;
 * anyone else's goes to the author, and runs here meanwhile if it only
 * changes the look. */
export type EditOutcome =
	| { kind: 'published'; version: string }
	| { kind: 'requested'; changeRequest: string; applied: boolean };

/** Where this device stands with a tool. */
export interface ToolStatus {
	/** This device made the tool. */
	author: boolean;
	openChangeRequests: number;
	/** It runs this person's own edit of the look. */
	localEdit: boolean;
	/** The author's newest version was refused, so this one stays. */
	updateRefused: boolean;
}

/** A change someone asked the tool's author for. */
export interface ChangeRequest {
	hash: string;
	author: string;
	summary: string;
	timestamp: number;
	changesRules: boolean;
	/** Made on an older version than the newest. */
	outdated: boolean;
	/** Whether the author may accept it. */
	acceptable: boolean;
}

/** What came of a change asked for in the tool editor. */
export interface ChangeTold {
	/** What the coding model says it did, for the person. */
	said: string;
	/** Whether the tool on show is other than before. */
	changed: boolean;
	/** How many things written in the editor the changed rules refuse, and
	 * so are gone from it. */
	dropped: number;
}

/** What became of a tool editor's draft when the person was done. */
export type Finished =
	| { kind: 'created'; toolId: string }
	| { kind: 'published' }
	| { kind: 'requested'; applied: boolean };

export class Backend {
	tools = signal<Tool[]>([]);
	private toolApis = new Map<string, ToolApi>();

	/** Resolves once the installed tools are known, so the launcher never
	 * shows as empty while they load; they then stay in sync. */
	static async start(): Promise<Backend> {
		const backend = new Backend();
		await new Promise<void>(resolve => {
			let latest = 0;
			subscribe<string[]>('subscribe_to_tools', {}, async ids => {
				const asked = ++latest;
				const tools = await Promise.all(ids.map(id => backend.readTool(id)));
				// A newer list may have come while this one was read.
				if (asked !== latest) return;
				backend.tools.value = tools;
				resolve();
			});
		});
		return backend;
	}

	async deleteTool(toolId: string) {
		await invoke('delete_tool', { toolId });
		this.toolApis.delete(toolId);
	}

	/** Resolves with the hash the blob can be shown and shared by. */
	putBlob(bytes: Uint8Array) {
		return invoke<string>('put_blob', { bytes: [...bytes] });
	}

	blobUrl(blobHash: string) {
		return convertFileSrc(blobHash, BLOBS_SCHEME);
	}

	/** Gets the tool a link or a tool file points to and checks it works. */
	checkTool(url: string) {
		return invoke<Checked>('check_tool', { url });
	}

	install(pendingId: string) {
		return invoke<string>('install', { pendingId });
	}

	cancelInstall(pendingId: string) {
		return invoke<void>('cancel_install', { pendingId });
	}

	/** Hands the tool to the mailbox; resolves with the link that installs it,
	 * for a week. */
	shareTool(toolId: string) {
		return invoke<string>('share_tool', { toolId });
	}

	/** Edits the tool with an edited zip of it, as a coding agent hands it
	 * back. `summary` tells the tool's author what changed, when it is not
	 * the author who edits. */
	editTool(toolId: string, zip: Uint8Array, summary: string) {
		return invoke<EditOutcome>('edit_tool', {
			toolId,
			zip: [...zip],
			summary,
		});
	}

	/** Starts editing the tool, on a draft of its files and a copy of its
	 * data; resolves with the editor's id. */
	openEditor(toolId: string) {
		return invoke<string>('open_editor', { toolId });
	}

	/** Starts editing a blank tool, which becomes a tool when the person is
	 * done; resolves with the editor's id. */
	createInEditor(name: string) {
		return invoke<string>('create_in_editor', { name });
	}

	/** Has the coding agent change the editor's draft. Rejects with
	 * `stopped` if `stopRequest` cut it short. */
	requestChange(editorId: string, request: string) {
		return invoke<ChangeTold>('request_change', { editorId, request });
	}

	/** Has the coding agent answer a question about the draft. */
	askQuestion(editorId: string, question: string) {
		return invoke<string>('ask_question', { editorId, question });
	}

	stopRequest(editorId: string) {
		return invoke<void>('stop_request', { editorId });
	}

	/** The draft becomes an edit of its tool, or a new tool. Resolves with
	 * what became of it, or nothing if nothing was changed. */
	finishEditing(editorId: string) {
		return invoke<Finished | null>('finish_editing', { editorId });
	}

	discardEditing(editorId: string) {
		return invoke<void>('discard_editing', { editorId });
	}

	/** What it takes to talk to the voice model through the agent gateway. */
	voiceSession() {
		return invoke<VoiceSession>('voice_session');
	}

	/** The app's client id at Google, or nothing in a build that signs
	 * nobody in. */
	googleClientId() {
		return invoke<string | null>('google_client_id');
	}

	/** Signs someone in at the agent gateway with the token the phone's
	 * sheet gave for them. Resolves with their session. */
	signIn(provider: 'google', token: string) {
		return invoke<string>('sign_in', { provider, token });
	}

	/** The session of whoever is signed in, or that nobody is: it goes with
	 * every call to the tool editor's models. */
	setSession(session: string | null) {
		return invoke<void>('set_session', { session });
	}

	/** Hands the agent gateway the plan the phone's store sold, for
	 * whoever is signed in. Rejects with `signed-out` if nobody is. */
	handOverPlan(plan: BoughtPlan) {
		return invoke<void>('hand_over_plan', { plan });
	}

	/** Where the draft of a tool editor is shown from. */
	draftUrl(editorId: string, path: string) {
		return this.toolUrl(`${editorId}.draft`, path);
	}

	/** What answers the draft's calls: the editor's stand-in backend. */
	draftApi(editorId: string): ToolApi {
		return new DraftToolApi(editorId);
	}

	toolStatus(toolId: string) {
		return invoke<ToolStatus>('tool_status', { toolId });
	}

	/** The changes people asked the tool's author for that no version took
	 * in yet. Empty for anyone but the author. */
	changeRequests(toolId: string) {
		return invoke<ChangeRequest[]>('change_requests', { toolId });
	}

	/** Clones the tool as a new tool of this device's; resolves with the
	 * clone's id. */
	cloneTool(toolId: string, name: string) {
		return invoke<string>('clone_tool', { toolId, name });
	}

	/** Takes a change in, as the tool's author: everyone gets it. */
	acceptChangeRequest(toolId: string, changeRequest: string) {
		return invoke<string>('accept_change_request', { toolId, changeRequest });
	}

	/** The tool files the system opened with the app since the last call. */
	takeOpenedFiles() {
		return invoke<string[]>('take_opened_files');
	}

	/** Shows the tool in a window of its own, where there are windows;
	 * resolves with whether it did. */
	showToolWindow(toolId: string) {
		return invoke<boolean>('show_tool_window', { toolId });
	}

	/** Starts the tool's network, which runs until `closeTool`. */
	openTool(toolId: string) {
		return invoke<void>('open_tool', { toolId });
	}

	closeTool(toolId: string) {
		return invoke<void>('close_tool', { toolId });
	}

	private async readTool(id: string): Promise<Tool> {
		try {
			const response = await fetch(this.toolUrl(id, 'manifest.json'));
			if (!response.ok) throw new Error(response.statusText);
			const manifest: { name: string; icon: string } = await response.json();
			return {
				id,
				name: manifest.name,
				iconUrl: this.toolUrl(id, manifest.icon),
			};
		} catch {
			return { id, name: m.tool_broken() };
		}
	}

	toolUrl(toolId: string, path: string) {
		// convertFileSrc would encode the slashes of a path, so it only gives
		// the platform's way of writing the scheme's root.
		return `${convertFileSrc('', TOOL_SCHEME)}${toolId}/${path}`;
	}

	toolApi(toolId: string) {
		const existing = this.toolApis.get(toolId);
		if (existing !== undefined) return existing;
		const created = new TauriToolApi(toolId);
		this.toolApis.set(toolId, created);
		return created;
	}
}

export let backend: Backend;

export async function startBackend() {
	backend = await Backend.start();
}
