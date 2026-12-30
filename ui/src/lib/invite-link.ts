import { queryOptions } from '@tanstack/svelte-query';
import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { toast, withPreloader } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { getLocale } from './paraglide/runtime.js';
import { queryClient } from './queries/client';
import { keys } from './queries/keys';
import type { Tool } from './queries/tools';

/** `null` for someone else's tool whose author has invited nobody yet. */
export const inviteLinkQuery = (toolId: string) =>
	queryOptions({
		queryKey: keys.inviteLink(toolId),
		queryFn: () => commands.inviteLink(toolId, null, getLocale()),
		// Its author may have reset it since.
		staleTime: 0,
		gcTime: 0,
	});

/** Asks first: the link that went around stops working. */
export function resetInviteLink(tool: Tool) {
	f7.dialog.confirm(
		m.tool_invite_reset_confirm(),
		escapeHtml(tool.name),
		async () => {
			const link = await withPreloader(
				m.tool_invite_resetting(),
				m.tool_invite_reset_failed(),
				() => commands.resetInviteLink(tool.id, getLocale()),
			);
			const { queryKey } = inviteLinkQuery(tool.id);
			// Its answer may have been lost on the way: which link works now is asked.
			if (!link) return queryClient.invalidateQueries({ queryKey });
			queryClient.setQueryData(queryKey, link);
			toast(m.tool_invite_reset_done());
		},
	);
}
