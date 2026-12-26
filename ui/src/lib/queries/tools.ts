import { queryOptions } from '@tanstack/svelte-query';

import { type InstalledTool, commands } from '../bindings';
import { m } from '../paraglide/messages.js';
import { toolIconUrl } from '../tool-files';
import { keys } from './keys';

export interface Tool {
	id: string;
	name: string;
	/** Missing when its files no longer make a tool. */
	iconUrl?: string;
}

function shown({ id, manifest }: Pick<InstalledTool, 'id' | 'manifest'>): Tool {
	if (!manifest) return { id, name: m.tool_broken() };
	return { id, name: manifest.name, iconUrl: toolIconUrl(id, manifest.icon) };
}

export type InstalledTools = (Tool & {
	bundle: string;
	isIdentityTool: boolean;
})[];

export const toolQueries = {
	installed: () =>
		queryOptions({
			queryKey: keys.installedTools,
			// And the bundle each runs, which opening a tool may move it from.
			queryFn: async () =>
				(await commands.installedTools()).map(tool => ({
					...shown(tool),
					bundle: tool.bundle,
					isIdentityTool: tool.isIdentityTool,
				})),
		}),
	about: (toolId: string) =>
		queryOptions({
			queryKey: keys.tool(toolId),
			queryFn: async () => {
				const about = await commands.tool(toolId);
				return {
					...shown(about),
					isAuthor: about.isAuthor,
					microphonePermission: about.microphonePermission,
				};
			},
		}),
	versions: (toolId: string) =>
		queryOptions({
			queryKey: keys.toolVersions(toolId),
			queryFn: () => commands.toolVersions(toolId),
		}),
	changeRequestsToAnswer: (toolId: string) =>
		queryOptions({
			queryKey: keys.changeRequestsToAnswer(toolId),
			queryFn: () => commands.changeRequestsToAnswer(toolId),
		}),
	myNewestChangeRequest: (toolId: string) =>
		queryOptions({
			queryKey: keys.myNewestChangeRequest(toolId),
			queryFn: () => commands.myNewestChangeRequest(toolId),
		}),
	bridgedCallPermissions: (toolId: string) =>
		queryOptions({
			queryKey: keys.bridgedCallPermissions(toolId),
			queryFn: () => commands.getBridgedCallPermissions(toolId),
			// Which tools can answer changes with any of them.
			staleTime: 0,
		}),
};
