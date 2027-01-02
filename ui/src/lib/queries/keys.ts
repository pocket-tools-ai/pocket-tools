// Nested, so that what changes a tool as a whole has all of it read again.
import type { Changed } from '../bindings';

const toolChangeRequests = (toolId: string) =>
	['tool', toolId, 'changeRequests'] as const;

export const keys = {
	installedTools: ['installedTools'] as const,
	brokenTools: ['installedTools', 'broken'] as const,
	identity: ['identity'] as const,
	identityName: ['identity', 'name'] as const,
	identityAvatarUrl: ['identity', 'avatarUrl'] as const,
	tool: (toolId: string) => ['tool', toolId] as const,
	toolChangeRequests,
	changeRequestsToAnswer: (toolId: string) =>
		[...toolChangeRequests(toolId), 'toAnswer'] as const,
	myChangeRequests: (toolId: string) =>
		[...toolChangeRequests(toolId), 'mine'] as const,
	toolAuthors: (toolId: string) => ['tool', toolId, 'authors'] as const,
	/** The same one always is the same picture. */
	authorAvatarUrl: (avatar: string) => ['author-avatar', avatar] as const,
	authorRequests: (toolId: string) =>
		[...toolChangeRequests(toolId), 'authors'] as const,
	bridgedCallPermissions: (toolId: string) =>
		['tool', toolId, 'bridged-call-permissions'] as const,
	inviteLink: (toolId: string) => ['tool', toolId, 'invite-link'] as const,
	draft: (editorId: string) => ['draft', editorId] as const,
};

export function keyOf(changed: Changed): readonly string[] {
	switch (changed.kind) {
		case 'installedTools':
			return keys.installedTools;
		case 'tool':
			return keys.tool(changed.toolId);
		case 'toolChangeRequests':
			return keys.toolChangeRequests(changed.toolId);
		case 'draft':
			return keys.draft(changed.editorId);
	}
}
