import { queryOptions } from '@tanstack/svelte-query';

import { toolFileUrl } from '../backend/tool-files';
import { type InstalledTool, commands } from '../bindings';
import { m } from '../paraglide/messages.js';
import { keys } from './keys';

export interface Tool {
	id: string;
	name: string;
	/** Missing when its files no longer make a tool. */
	iconUrl?: string;
}

function shown({ id, manifest }: InstalledTool): Tool {
	if (!manifest) return { id, name: m.tool_broken() };
	return { id, name: manifest.name, iconUrl: toolFileUrl(id, manifest.icon) };
}

export const toolQueries = {
	installed: () =>
		queryOptions({
			queryKey: keys.installedTools,
			queryFn: async () => (await commands.installedTools()).map(shown),
		}),
	about: (toolId: string) =>
		queryOptions({
			queryKey: keys.tool(toolId),
			queryFn: async () => {
				const about = await commands.tool(toolId);
				return { ...shown(about), isAuthor: about.isAuthor };
			},
		}),
	versions: (toolId: string) =>
		queryOptions({
			queryKey: keys.toolVersions(toolId),
			queryFn: () => commands.toolVersions(toolId),
		}),
	changeRequests: (toolId: string) =>
		queryOptions({
			queryKey: keys.toolChangeRequests(toolId),
			queryFn: () => commands.toolChangeRequests(toolId),
		}),
};
