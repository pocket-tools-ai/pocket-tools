import { goBack } from './back-button';
import {
	type EphemeralMessage,
	type LoggedOp,
	type Member,
	type TopicLog,
	commands,
	events,
} from './bindings';
import { saveSession } from './gateway';
import { installFromFile } from './links';
import { queryClient } from './queries/client';
import { toolQueries } from './queries/tools';
import { setTheme } from './theme';
import { ToolApi } from './tool-api';
import { toolFileUrl } from './tool-files';
import { lastRoute } from './tool-routes';
import { toolOfThisWindow } from './tool-window';
import { simulateVoice } from './voice/voice';

declare global {
	interface Window {
		appForTests: ToolApiForTests;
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

// Each test's device has one tool at most: the one a tool's own window is
// of, or the one the launcher lists.
async function onlyToolId(): Promise<string> {
	if (toolOfThisWindow) return toolOfThisWindow;
	const installed = await queryClient.query(toolQueries.installed());
	const tool = installed.find(({ isIdentityTool }) => !isIdentityTool);
	if (!tool) throw new Error('there is no tool on this device');
	return tool.id;
}

/** What the end-to-end tests do with the device's only tool. */
const appForTests = {
	/** As the system hands the running app a tool file the person opened. */
	openToolFile: installFromFile,
	/** A file of the version of the tool this device runs. */
	toolFile: async (path: string) => {
		const toolId = await onlyToolId();
		const response = await fetch(toolFileUrl(toolId, path));
		return response.text();
	},
	/** As Android's back button or gesture: the app listens to it only
	 * there. */
	pressBack: goBack,
	/** Starts the interface again in another platform's look. */
	setTheme,
	/** A voice where there is no voice model to talk to.
	 * The voice hears someone talk, shows `heard` as what they said and
	 * `said` as its answer, and asks for the change `requested`. It names
	 * the tool `named`, as when someone says what it is called. */
	simulateVoice: ({
		heard = '',
		said = '',
		requested = '',
		named = '',
	} = {}) => {
		const talking = () => 0.45 + 0.25 * Math.sin(performance.now() / 180);
		simulateVoice(async (_session, options) => {
			setTimeout(() => {
				if (heard) options.onHeard(heard);
				if (said) options.onSaid(said, true, false);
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
	},
	/** The name the simulated voice last gave a tool, once it was given. */
	lastNamed: () => lastNamed,
	/** What signing in leaves the app with, without the provider's sheet. */
	signInAs: saveSession,
	/** The link the person gets when they share the tool: where they last
	 * were in it. */
	shareLink: async () => {
		const toolId = await onlyToolId();
		return commands.shareTool(toolId, lastRoute(toolId));
	},
	/** The next time the person changes a permission, it can't be saved. */
	failToSavePermissions: () => {
		const save = commands.setBridgedCallPermissions;
		commands.setBridgedCallPermissions = async () => {
			commands.setBridgedCallPermissions = save;
			throw new Error('there is no room left');
		};
	},
	call: async (method: string, args: unknown[]) =>
		toolApi(await onlyToolId()).call(method, args),
	/** Every operation the topic's logs hold now. */
	ops: async (topicId: string) => {
		const api = toolApi(await onlyToolId());
		const logs = (await api.call('allLogsForTopic', [topicId])) as TopicLog[];
		const whole = logs.map(
			({ logId, length }) =>
				api.call('getLog', [topicId, logId, 0, length]) as Promise<LoggedOp[]>,
		);
		return (await Promise.all(whole)).flat();
	},
	/** The short-lived messages heard so far; the first call starts listening. */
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
	/** Who is in the private topic now. */
	members: async (topicId: string) =>
		(await toolApi(await onlyToolId()).call('getMembers', [
			topicId,
		])) as Member[],
};

export type ToolApiForTests = typeof appForTests;

/** The end-to-end tests reach a tool's data the way the tool itself does,
 * from the launcher's window: without entering the tool's own window and
 * frame, which a desktop shows only while the tool is open. */
export function exposeAppToTests() {
	window.appForTests = appForTests;
	events.toolClosed.listen(({ payload: toolId }) => {
		for (const watched of watchedByTool.get(toolId)?.values() ?? []) {
			watched.stop();
		}
		watchedByTool.delete(toolId);
	});
}
