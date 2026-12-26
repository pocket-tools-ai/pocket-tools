// Under a tool's key is everything about it, so that what changes it as a
// whole makes all of it be read again.
import type { Changed } from '../bindings';

const toolChangeRequests = (toolId: string) =>
	['tool', toolId, 'changeRequests'] as const;

export const keys = {
	installedTools: ['installedTools'] as const,
	/** Both of the next two. */
	identity: ['identity'] as const,
	identityName: ['identity', 'name'] as const,
	identityAvatarUrl: ['identity', 'avatarUrl'] as const,
	identityPermissions: ['identityPermissions'] as const,
	tool: (toolId: string) => ['tool', toolId] as const,
	toolVersions: (toolId: string) => ['tool', toolId, 'versions'] as const,
	/** Both of the next two. */
	toolChangeRequests,
	changeRequestsToAnswer: (toolId: string) =>
		[...toolChangeRequests(toolId), 'toAnswer'] as const,
	myNewestChangeRequest: (toolId: string) =>
		[...toolChangeRequests(toolId), 'myNewest'] as const,
	bridgedCallPermissions: (toolId: string) =>
		['tool', toolId, 'bridged-call-permissions'] as const,
	draft: (editorId: string) => ['draft', editorId] as const,
};

export function keyOf(changed: Changed): readonly string[] {
	switch (changed.kind) {
		case 'installedTools':
			return keys.installedTools;
		case 'tool':
			return keys.tool(changed.toolId);
		case 'toolVersions':
			return keys.toolVersions(changed.toolId);
		case 'toolChangeRequests':
			return keys.toolChangeRequests(changed.toolId);
		case 'draft':
			return keys.draft(changed.editorId);
	}
}
