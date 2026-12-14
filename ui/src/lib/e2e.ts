import { listen } from '@tauri-apps/api/event';

import type { EphemeralMessage, ToolLog, ToolMember } from './backend';
import { backend } from './backend';
import { installFrom } from './links';
import { setTheme } from './theme';
import { standInDictation, standInVoice } from './voice/voice';

declare global {
	interface Window {
		toolApiForTests: ToolApiForTests;
	}
}

interface Watched {
	latest: unknown;
	stop: () => void;
}

// A tool's subscriptions end with its node, so they are kept per opening.
const watchedByTool = new Map<string, Map<string, Watched>>();
let lastNamed = '';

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

// Each test's device has one tool at most.
function onlyToolId(): string {
	const [tool] = backend.tools.value;
	if (!tool) throw new Error('there is no tool on this device');
	return tool.id;
}

/** What the end-to-end tests do with the device's only tool. */
const toolApiForTests = {
	/** As the system hands the running app a link the person opened. */
	openLink: installFrom,
	/** A file of the version of the tool this device runs: the tool's frame
	 * is sandboxed away from the tests. */
	toolFile: async (path: string) => {
		const response = await fetch(backend.toolUrl(onlyToolId(), path));
		return response.text();
	},
	/** Starts the interface again in another platform's look. */
	setTheme,
	/** A voice and a dictation where there is no voice model to talk to.
	 * The voice hears someone talk, shows `heard` as what they said and
	 * `said` as its answer, and asks for the change `requested`. It names
	 * the tool `named`, as when someone says what it is called. Dictation
	 * hears `heard`. */
	standInVoice: ({
		heard = '',
		said = '',
		requested = '',
		named = '',
	} = {}) => {
		const talking = () => 0.45 + 0.25 * Math.sin(performance.now() / 180);
		standInVoice(async (_session, options) => {
			setTimeout(() => {
				if (heard) options.onHeard(heard, true);
				if (said) options.onSaid(said, true);
				if (requested) options.calls.requestChange(requested).catch(() => {});
				if (named)
					options.calls
						.nameTool(named)
						.then(() => (lastNamed = named))
						.catch(() => {});
			});
			return {
				setListening: () => {},
				levels: () => ({ person: talking(), model: 0 }),
				close: () => {},
			};
		});
		standInDictation(async (_session, options) => {
			setTimeout(() => heard && options.onHeard(heard));
			return {
				level: talking,
				finish: async () => heard,
				cancel: () => {},
			};
		});
	},
	/** The name the stand-in voice last gave a tool, once it was given. */
	lastNamed: () => lastNamed,
	/** The link the person gets when they share the tool. */
	shareLink: () => backend.shareTool(onlyToolId()),
	call: (method: string, args: unknown[]) =>
		backend.toolApi(onlyToolId()).call(method, args),
	/** What the topic's logs hold now; the first call starts watching them. */
	logs: (topicId: string) => {
		const toolId = onlyToolId();
		return watch<ToolLog[]>(toolId, `logs ${topicId}`, onLogs =>
			backend.toolApi(toolId).subscribeLogs(topicId, onLogs),
		);
	},
	/** The short-lived messages heard so far; the first call starts listening. */
	ephemeral: () => {
		const toolId = onlyToolId();
		return watch<EphemeralMessage[]>(toolId, 'ephemeral', onHeard => {
			const heard: EphemeralMessage[] = [];
			return backend.toolApi(toolId).onEphemeral(message => {
				heard.push(message);
				onHeard([...heard]);
			});
		});
	},
	/** Who is in the private topic now; the first call starts watching. */
	members: (topicId: string) => {
		const toolId = onlyToolId();
		return watch<ToolMember[]>(toolId, `members ${topicId}`, onMembers =>
			backend.toolApi(toolId).subscribeMembers(topicId, onMembers),
		);
	},
};

export type ToolApiForTests = typeof toolApiForTests;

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
