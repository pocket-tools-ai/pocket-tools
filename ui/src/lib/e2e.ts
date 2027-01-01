import { goBack } from './back-button';
import {
	type EphemeralMessage,
	type LoggedOp,
	type Member,
	commands,
	events,
} from './bindings';
import {
	forgetFirstSteps,
	markAllFirstStepsExplained,
} from './first-steps.svelte';
import { saveSession } from './gateway';
import { installFromFile } from './links';
import { getLocale } from './paraglide/runtime.js';
import { queryClient } from './queries/client';
import { toolQueries } from './queries/tools';
import { showTool } from './show-tool';
import { setTheme } from './theme';
import { ToolApi } from './tool-api';
import { toolFileUrl } from './tool-files';
import { lastRoute } from './tool-routes';
import { toolOfThisWindow } from './tool-window';
import { simulateVoice } from './voice/voice';

declare global {
	interface Window {
		appForTests: AppForTests;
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

const toolApi = (toolId: string) => new ToolApi({ tool: toolId });

// Each test's device has one tool at most.
async function onlyToolId(): Promise<string> {
	if (toolOfThisWindow) return toolOfThisWindow;
	const installed = await queryClient.query(toolQueries.installed());
	const tool = installed.find(({ isIdentityTool }) => !isIdentityTool);
	if (!tool) throw new Error('there is no tool on this device');
	return tool.id;
}

async function readForTests(method: string, args: unknown[]) {
	const api = toolApi(await onlyToolId());
	const answer = await api.call('query', ['for-tests', { method, args }]);
	return (answer as { output: unknown }).output;
}

const appForTests = {
	openToolFile: installFromFile,
	toolFile: async (path: string) => {
		const toolId = await onlyToolId();
		const response = await fetch(toolFileUrl(toolId, path));
		return response.text();
	},
	pressBack: goBack,
	markAllFirstStepsExplained,
	forgetFirstSteps,
	showToolAt: async (route: string) => showTool(await onlyToolId(), route),
	setTheme,
	/** `heard` is what the person says and `said` what the voice does. It asks for
	 * the change `requested`, and names the tool `named`. */
	simulateVoice: ({
		heard = '',
		said = '',
		requested = '',
		named = '',
	} = {}) => {
		const talking = () => 0.45 + 0.25 * Math.sin(performance.now() / 180);
		simulateVoice(async options => {
			setTimeout(() => {
				if (heard) options.onHeard(heard);
				if (said) options.onSaid(said, true);
				if (requested)
					options.calls.requestChange(requested, () => {}).catch(() => {});
				if (named)
					options.calls
						.nameTool(named)
						.then(() => (lastNamed = named))
						.catch(() => {});
			});
			return {
				setPaused: () => {},
				levels: () => ({ person: talking(), model: 0 }),
				close: () => {},
			};
		});
	},
	lastNamed: () => lastNamed,
	signInAs: saveSession,
	shareLink: async () => {
		const toolId = await onlyToolId();
		return commands.inviteLink(toolId, lastRoute(toolId), getLocale());
	},
	/** Only the next time. */
	failToSavePermissions: () => {
		const save = commands.setBridgedCallPermissions;
		commands.setBridgedCallPermissions = async () => {
			commands.setBridgedCallPermissions = save;
			throw new Error('there is no room left');
		};
	},
	/** What a tool's code calls on `ctx`, through the query and the mutation that
	 * the tests give every tool. */
	call: async (method: string, args: unknown[]) => {
		const api = toolApi(await onlyToolId());
		if (method === 'sendEphemeral') return api.call(method, args);
		return api.call('mutate', ['for-tests', { method, args }, []]);
	},
	ops: async (topicId: string) =>
		(await readForTests('operationsInOrder', [topicId])) as LoggedOp[],
	/** The first call starts listening. */
	ephemeral: async () => {
		const toolId = await onlyToolId();
		return watch<EphemeralMessage[]>(toolId, 'ephemeral', onHeard => {
			const heard: EphemeralMessage[] = [];
			return toolApi(toolId).onEvent(event => {
				if (event.kind !== 'ephemeral') return;
				heard.push(event.message);
				onHeard([...heard]);
			});
		});
	},
	members: async (topicId: string) =>
		(await readForTests('getMembers', [topicId])) as Member[],
};

export type AppForTests = typeof appForTests;

/** From the launcher's window: a tool's own is there only while it is open. */
export function exposeAppToTests() {
	window.appForTests = appForTests;
	events.toolClosed.listen(({ payload: toolId }) => {
		for (const watched of watchedByTool.get(toolId)?.values() ?? []) {
			watched.stop();
		}
		watchedByTool.delete(toolId);
	});
}
