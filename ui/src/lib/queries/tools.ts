import { queryOptions } from '@tanstack/svelte-query';

import { type BrokenTool, type InstalledTool, commands } from '../bindings';
import { m } from '../paraglide/messages.js';
import { toolIconUrl } from '../tool-files';
import { jpegUrl } from './identity';
import { keys } from './keys';

export interface Tool {
	id: string;
	name: string;
	/** Missing when its files don't even say its name. */
	iconUrl?: string;
}

function toolWithNameAndIcon({
	id,
	manifest,
	runningBundle,
	isIdentityTool,
}: Pick<InstalledTool, 'id' | 'manifest' | 'runningBundle'> & {
	isIdentityTool?: boolean;
}): Tool {
	if (!manifest) return { id, name: m.tool_broken() };
	// The app made it: its files are the same in every language.
	const name = isIdentityTool ? m.identity_title() : manifest.name;
	const iconUrl = toolIconUrl(id, manifest.icon, runningBundle);
	return { id, name, iconUrl };
}

export type InstalledTools = (Tool & {
	runningBundle: string;
	isIdentityTool: boolean;
	hasVersionsToMerge: boolean;
})[];

export const toolQueries = {
	installed: () =>
		queryOptions({
			queryKey: keys.installedTools,
			// Opening a tool may change the bundle it runs.
			queryFn: async () =>
				(await commands.installedTools()).map(tool => ({
					...toolWithNameAndIcon(tool),
					runningBundle: tool.runningBundle,
					isIdentityTool: tool.isIdentityTool,
					hasVersionsToMerge: tool.hasVersionsToMerge,
				})),
		}),
	/** Those the launcher shows: who the person is is the settings'. */
	inLauncher: () => ({
		...toolQueries.installed(),
		select: (tools: InstalledTools) =>
			tools.filter(tool => !tool.isIdentityTool),
	}),
	/** Those that don't compile in this version of the app. */
	broken: () =>
		queryOptions({
			queryKey: keys.brokenTools,
			queryFn: () => commands.brokenTools(),
		}),
	tool: (toolId: string) =>
		queryOptions({
			queryKey: keys.tool(toolId),
			queryFn: async () => {
				const tool = await commands.tool(toolId);
				return {
					...toolWithNameAndIcon(tool),
					isAuthor: tool.isAuthor,
					microphonePermission: tool.microphonePermission,
					outsideLinksPermission: tool.outsideLinksPermission,
					externalDomains: tool.externalDomains,
				};
			},
		}),
	changeRequestsToAnswer: (toolId: string) =>
		queryOptions({
			queryKey: keys.changeRequestsToAnswer(toolId),
			queryFn: () => commands.changeRequestsToAnswer(toolId),
		}),
	/** Newest first. */
	myChangeRequests: (toolId: string) =>
		queryOptions({
			queryKey: keys.myChangeRequests(toolId),
			queryFn: () => commands.myChangeRequests(toolId),
		}),
	authors: (toolId: string) =>
		queryOptions({
			queryKey: keys.toolAuthors(toolId),
			queryFn: () => commands.toolAuthors(toolId),
		}),
	authorAvatarUrl: (avatar: string) =>
		queryOptions({
			queryKey: keys.authorAvatarUrl(avatar),
			queryFn: async () => jpegUrl(await commands.authorAvatarJpeg(avatar)),
			staleTime: Infinity,
		}),
	/** Of whoever wants to be one of its authors. */
	authorRequests: (toolId: string) =>
		queryOptions({
			queryKey: keys.authorRequests(toolId),
			queryFn: () => commands.authorRequests(toolId),
		}),
	bridgedCallPermissions: (toolId: string) =>
		queryOptions({
			queryKey: keys.bridgedCallPermissions(toolId),
			queryFn: () => commands.getBridgedCallPermissions(toolId),
			// Which tools can answer changes with any of them.
			staleTime: 0,
		}),
};

export async function findBrokenTool(
	toolId: string,
): Promise<BrokenTool | undefined> {
	const broken = await commands.brokenTool(toolId).catch(error => {
		console.error(`Could not tell whether ${toolId} is broken`, error);
		return null;
	});
	return broken ?? undefined;
}
