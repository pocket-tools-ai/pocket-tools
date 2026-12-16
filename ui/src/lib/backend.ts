import { convertFileSrc } from '@tauri-apps/api/core';
import { signal } from 'signalium';

import { type PageShown, type ToolChangeRequests, commands } from './bindings';
import { m } from './paraglide/messages.js';
import type { BoughtPlan } from './plan';
import { subscribe } from './subscriptions';
import { ToolApi } from './tool-api';

const TOOL_SCHEME = 'tool';

/** An installed tool as its manifest shows it; `iconUrl` is missing when
 * its files no longer make a tool. */
export interface Tool {
	id: string;
	name: string;
	iconUrl?: string;
}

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
		await commands.deleteTool(toolId);
		this.toolApis.delete(toolId);
	}

	/** Gets the tool a link or a tool file points to and checks it works. */
	checkTool(url: string) {
		return commands.checkTool(url);
	}

	install(pendingId: string) {
		return commands.install(pendingId);
	}

	cancelInstall(pendingId: string) {
		return commands.cancelInstall(pendingId);
	}

	/** Hands the tool to the relay; resolves with the link that installs it,
	 * for a week. */
	shareTool(toolId: string) {
		return commands.shareTool(toolId);
	}

	saveToolFile(toolId: string, path: string) {
		return commands.saveToolFile(toolId, path);
	}

	/** Starts editing the tool, on a draft of its files and a copy of its
	 * data; resolves with the editor's id. */
	openEditor(toolId: string) {
		return commands.openEditor(toolId);
	}

	/** Starts editing a blank tool, which becomes a tool when the person is
	 * done; resolves with the editor's id. */
	createInEditor(name: string) {
		return commands.createInEditor(name);
	}

	/** Gives the editor's draft another name, without the coding agent;
	 * resolves with the name as it was kept. */
	renameDraft(editorId: string, name: string) {
		return commands.renameDraft(editorId, name);
	}

	/** Has the coding agent change the editor's draft. Rejects with
	 * `stopped` if `stopRequest` cut it short. */
	requestChange(editorId: string, request: string) {
		return commands.requestChange(editorId, request);
	}

	/** Has the coding agent answer a question about the draft. */
	askQuestion(editorId: string, question: string) {
		return commands.askQuestion(editorId, question);
	}

	stopRequest(editorId: string) {
		return commands.stopRequest(editorId);
	}

	/** The draft becomes an edit of its tool, or a new tool. Resolves with
	 * what became of it, or nothing if nothing was changed. */
	finishEditing(editorId: string) {
		return commands.finishEditing(editorId);
	}

	discardEditing(editorId: string) {
		return commands.discardEditing(editorId);
	}

	/** What it takes to talk to the voice model through the agent gateway. */
	voiceSession() {
		return commands.voiceSession();
	}

	/** The app's client id at Google, or nothing in a build that signs
	 * nobody in. */
	googleClient() {
		return commands.googleClient();
	}

	/** Signs someone in at the agent gateway with the token the phone's
	 * sheet gave for them. Resolves with their session. */
	signIn(provider: 'google', token: string) {
		return commands.signIn(provider, token);
	}

	/** The session of whoever is signed in, or that nobody is: it goes with
	 * every call to the tool editor's models. */
	setSession(session: string | null) {
		return commands.setSession(session);
	}

	/** Hands the agent gateway the plan the phone's store sold, for
	 * whoever is signed in. Rejects with `signed-out` if nobody is. */
	handOverPlan(plan: BoughtPlan) {
		return commands.handOverPlan(plan);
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
		return commands.draftRendered(request, page);
	}

	/** Opens every tool's network for a moment, so that change requests and
	 * their answers come in. */
	catchUpOnChangeRequests() {
		return commands.catchUpOnChangeRequests();
	}

	/** Starts trying a change request, as the tool's author: a draft that is
	 * the request on the newest version, on a copy of the tool's data.
	 * Resolves with the editor's id. */
	openChangeRequest(toolId: string, changeRequest: string) {
		return commands.openChangeRequest(toolId, changeRequest);
	}

	/** Has the coding agent tell the author what the request the editor
	 * tries does, from its files. */
	describeChangeRequest(editorId: string) {
		return commands.describeChangeRequest(editorId);
	}

	/** Has the coding agent bring over what the request and the newest
	 * version both changed. */
	resolveConflicts(editorId: string) {
		return commands.resolveConflicts(editorId);
	}

	/** Turns down the request the editor tries, and closes the editor. */
	declineChangeRequest(editorId: string) {
		return commands.declineChangeRequest(editorId);
	}

	/** Clones the tool as a new tool of this device's; resolves with the
	 * clone's id. */
	cloneTool(toolId: string, name: string) {
		return commands.cloneTool(toolId, name);
	}

	/** The tool files the system opened with the app since the last call. */
	takeOpenedFiles() {
		return commands.takeOpenedFiles();
	}

	/** Shows the tool in a window of its own, where there are windows;
	 * resolves with whether it did. */
	showToolWindow(toolId: string) {
		return commands.showToolWindow(toolId);
	}

	/** Starts the tool's network, which runs until `closeTool`. */
	openTool(toolId: string) {
		return commands.openTool(toolId);
	}

	closeTool(toolId: string) {
		return commands.closeTool(toolId);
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
