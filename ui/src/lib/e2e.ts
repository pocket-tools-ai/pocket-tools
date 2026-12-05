import type { ToolLog } from './backend';
import { backend } from './context';

declare global {
	interface Window {
		toolApiForTests: typeof toolApiForTests;
	}
}

interface WatchedLogs {
	latest: ToolLog[];
	stop: () => void;
}

// A tool's log subscriptions end with its node, so they are kept per opening.
const watchedLogs = new Map<string, Map<string, WatchedLogs>>();

const toolApiForTests = {
	toolIds: () => backend.tools.value.map(tool => tool.id),
	call: (toolId: string, method: string, args: unknown[]) =>
		backend.toolApi(toolId, false).call(method, args),
	/** What the topic's logs hold now; the first call starts watching them. */
	logs(toolId: string, ref: string): ToolLog[] {
		const watched = watchedLogs.get(toolId) ?? new Map<string, WatchedLogs>();
		watchedLogs.set(toolId, watched);
		let logs = watched.get(ref);
		if (logs === undefined) {
			const started: WatchedLogs = { latest: [], stop: () => {} };
			started.stop = backend
				.toolApi(toolId, false)
				.subscribeLogs(ref, latest => (started.latest = latest));
			watched.set(ref, started);
			logs = started;
		}
		return logs.latest;
	},
};

/** Tools run in a cross-origin frame WebDriver can't enter, so the end-to-end
 * tests reach a tool's data the way the tool itself does. */
export function exposeToolApiToTests() {
	window.toolApiForTests = toolApiForTests;
	const closeTool = backend.closeTool.bind(backend);
	backend.closeTool = async (toolId: string) => {
		for (const logs of watchedLogs.get(toolId)?.values() ?? []) logs.stop();
		watchedLogs.delete(toolId);
		await closeTool(toolId);
	};
}
