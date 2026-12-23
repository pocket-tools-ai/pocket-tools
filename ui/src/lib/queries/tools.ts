import { queryOptions } from '@tanstack/svelte-query';

import { type InstalledTool, commands } from '../bindings';
import { m } from '../paraglide/messages.js';
import { toolFileUrl } from '../tool-files';
import { keys } from './keys';

export interface Tool {
	id: string;
	name: string;
	iconUrl: string;
}

function shown({ id, name }: Pick<InstalledTool, 'id' | 'name'>): Tool {
	return { id, name, iconUrl: toolFileUrl(id, 'icon.svg') };
}

export const toolQueries = {
	installed: () =>
		queryOptions({
			queryKey: keys.installedTools,
			// And the bundle each runs, which opening a tool may move it from.
			queryFn: async () =>
				(await commands.installedTools()).map(tool => ({
					...shown(tool),
					bundle: tool.bundle,
				})),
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
