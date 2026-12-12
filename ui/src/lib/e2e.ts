import { listen } from '@tauri-apps/api/event';

import type { EphemeralMessage, ToolLog, ToolMember } from './backend';
import { backend } from './backend';
import { installFrom } from './links';
import { setTheme } from './theme';

declare global {
	interface Window {
		toolApiForTests: typeof toolApiForTests;
	}
}

interface Watched {
	latest: unknown;
	stop: () => void;
}

// A tool's subscriptions end with its node, so they are kept per opening.
const watchedByTool = new Map<string, Map<string, Watched>>();

function watch<T>(
	toolId: string,
	what: string,
	subscribe: (onValue: (value: T) => void) => () => void,
): T {
	const watched = watchedByTool.get(toolId) ?? new Map<string, Watched>();
	watchedByTool.set(toolId, watched);
	let current = watched.get(what);
	if (current === undefined) {
		const started: Watched = { latest: [], stop: () => {} };
		started.stop = subscribe(value => (started.latest = value));
		watched.set(what, started);
		current = started;
	}
	return current.latest as T;
}

const toolApiForTests = {
	/** As the system hands the running app a link the person opened. */
	openLink: installFrom,
	toolIds: () => backend.tools.value.map(tool => tool.id),
	/** Starts the interface again in another platform's look. */
	setTheme,
	/** The link the person gets when they share the tool. */
	shareLink: (toolId: string) => backend.shareTool(toolId),
	call: (toolId: string, method: string, args: unknown[]) =>
		backend.toolApi(toolId).call(method, args),
	/** What the topic's logs hold now; the first call starts watching them. */
	logs: (toolId: string, topicId: string) =>
		watch<ToolLog[]>(toolId, `logs ${topicId}`, onLogs =>
			backend.toolApi(toolId).subscribeLogs(topicId, onLogs),
		),
	/** The short-lived messages heard so far; the first call starts listening. */
	ephemeral: (toolId: string) =>
		watch<EphemeralMessage[]>(toolId, 'ephemeral', onHeard => {
			const heard: EphemeralMessage[] = [];
			return backend.toolApi(toolId).onEphemeral(message => {
				heard.push(message);
				onHeard([...heard]);
			});
		}),
	/** Who is in the private topic now; the first call starts watching. */
	members: (toolId: string, topicId: string) =>
		watch<ToolMember[]>(toolId, `members ${topicId}`, onMembers =>
			backend.toolApi(toolId).subscribeMembers(topicId, onMembers),
		),
};

/** Tools run in a cross-origin frame WebDriver can't enter, so the end-to-end
 * tests reach a tool's data the way the tool itself does. */
export function exposeToolApiToTests() {
	window.toolApiForTests = toolApiForTests;
	listen<string>('tool-closed', ({ payload: toolId }) => {
		for (const watched of watchedByTool.get(toolId)?.values() ?? []) {
			watched.stop();
		}
		watchedByTool.delete(toolId);
	});
}
