import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { signal } from 'signalium';

import { m } from './paraglide/messages.js';
import type { BoughtPlan } from './plan';
import { subscribe } from './subscriptions';
import { ToolApi } from './tool-api';
import type { VoiceSession } from './voice/voice';

const TOOL_SCHEME = 'tool';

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

/** An operation as a tool reads it from a log: with the log it is in, and
 * its position there. */
export interface LoggedOp extends ToolOp {
	logId: string;
	position: number;
}

/** One log of a topic, and how many valid operations it holds. */
export interface TopicLog {
	logId: string;
	author: string;
	length: number;
}

/** A log has new operations: how long it is now. */
export interface NewOperations extends TopicLog {
	topicId: string;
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

/** A change someone asked a tool's author for. What it changes, it doesn't
 * say: the author's coding agent tells them, from its files. */
export interface ChangeRequest {
	hash: string;
	timestamp: number;
	state: 'waiting' | 'accepted' | 'declined';
	/** It changes the rules of the version it was made on. */
	changesRules: boolean;
	/** Made on an older version than the newest. */
	outdated: boolean;
	/** The files it adds, changes or removes, once it is on the device. */
	touches: string[] | null;
}

/** A tool's change requests, as this device is concerned with them. */
export interface ToolChangeRequests {
	/** This device made the tool: it answers requests, and asks for none. */
	isAuthor: boolean;
	/** For the author: those waiting for an answer, newest first. */
	waiting: ChangeRequest[];
	/** For anyone else: the newest they asked for. */
	mine: ChangeRequest | null;
}

/** What came of bringing over what a change request and the newest version
 * both changed. */
export interface Resolved {
	change: Change | null;
	/** The files whose side of the request did not come over. */
	leftOut: string[];
}

/** What came of a change asked for in the tool editor. */
export interface Change {
	/** What the coding model says it did, for the person. */
	said: string;
	/** Whether the tool on show is other than before. */
	changed: boolean;
	/** What the tool is called after it. */
	name: string;
}

/** Something the render probe found on the page. */
export interface PageFinding {
	kind: string;
	at: string;
	message: string;
}

/** What a draft's page showed once it loaded and settled, as the probe in
 * it measured. */
export interface RenderReport {
	errors: PageFinding[];
	layout: PageFinding[];
	outline: string[];
}

export type PageShown = { rendered: RenderReport } | { notRendered: string };

/** What became of a tool editor's draft when the person was done. */
/** The author's draft is published; anyone else's goes to the author. */
export type Finished =
	| { kind: 'created'; toolId: string }
	| { kind: 'published' }
	| { kind: 'requested' }
	| { kind: 'accepted' };

export class Backend {
	tools = signal<Tool[]>([]);
	/** Each installed tool's change requests, by its id. */
	changeRequests = signal<Record<string, ToolChangeRequests>>({});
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
		subscribe<Record<string, ToolChangeRequests>>(
			'subscribe_to_change_requests',
			{},
			requests => {
				backend.changeRequests.value = requests;
			},
		);
		return backend;
	}

	async deleteTool(toolId: string) {
		await invoke('delete_tool', { toolId });
		this.toolApis.delete(toolId);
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

	/** Hands the tool to the relay; resolves with the link that installs it,
	 * for a week. */
	shareTool(toolId: string) {
		return invoke<string>('share_tool', { toolId });
	}

	saveToolFile(toolId: string, path: string) {
		return invoke<void>('save_tool_file', { toolId, path });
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

	/** Gives the editor's draft another name, without the coding agent;
	 * resolves with the name as it was kept. */
	renameDraft(editorId: string, name: string) {
		return invoke<string>('rename_draft', { editorId, name });
	}

	/** Has the coding agent change the editor's draft. Rejects with
	 * `stopped` if `stopRequest` cut it short. */
	requestChange(editorId: string, request: string) {
		return invoke<Change>('request_change', { editorId, request });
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
	googleClient() {
		return invoke<{ id: string; secret: string | null } | null>(
			'google_client',
		);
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
	draftApi(editorId: string) {
		return new ToolApi({ editor: editorId });
	}

	/** Where the files a tool editor's check renders are served from, with a
	 * probe in `index.html` that reports what the page shows. */
	renderUrl(editorId: string, path: string) {
		return this.toolUrl(`${editorId}.render`, path);
	}

	/** What answers the calls of the page a check renders: a copy of the
	 * editor's stand-in backend, on the files rendered, apart from the draft
	 * on show. */
	renderApi(editorId: string) {
		return new ToolApi({ render: editorId });
	}

	/** Hands the check what came of rendering the draft it asked for. */
	draftRendered(request: number, page: PageShown) {
		return invoke<void>('draft_rendered', { request, page });
	}

	/** Opens every tool's network for a moment, so that change requests and
	 * their answers come in. */
	catchUpOnChangeRequests() {
		return invoke<void>('catch_up_on_change_requests');
	}

	/** Starts trying a change request, as the tool's author: a draft that is
	 * the request on the newest version, on a copy of the tool's data.
	 * Resolves with the editor's id. */
	openChangeRequest(toolId: string, changeRequest: string) {
		return invoke<string>('open_change_request', { toolId, changeRequest });
	}

	/** Has the coding agent tell the author what the request the editor
	 * tries does, from its files. */
	describeChangeRequest(editorId: string) {
		return invoke<string>('describe_change_request', { editorId });
	}

	/** Has the coding agent bring over what the request and the newest
	 * version both changed. */
	resolveConflicts(editorId: string) {
		return invoke<Resolved>('resolve_conflicts', { editorId });
	}

	/** Turns down the request the editor tries, and closes the editor. */
	declineChangeRequest(editorId: string) {
		return invoke<void>('decline_change_request', { editorId });
	}

	/** Clones the tool as a new tool of this device's; resolves with the
	 * clone's id. */
	cloneTool(toolId: string, name: string) {
		return invoke<string>('clone_tool', { toolId, name });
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
		const created = new ToolApi({ tool: toolId });
		this.toolApis.set(toolId, created);
		return created;
	}
}

export let backend: Backend;

export async function startBackend() {
	backend = await Backend.start();
}
