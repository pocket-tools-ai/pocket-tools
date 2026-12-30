import type { Permission } from './bindings';
import { commands } from './bindings';
import { doneOrAlert } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { askPermission } from './permission-dialog';
import { mutate } from './queries/client';
import type { SiteDecisions } from './tool-api';

export function saveSitesPermission(
	toolId: string,
	sites: string[],
	permission: Permission,
) {
	return doneOrAlert(m.permission_save_failed(), () =>
		mutate(commands.setSitesPermission(toolId, sites, permission)),
	);
}

export function sitesAsText(sites: string[]) {
	return new Intl.ListFormat(document.documentElement.lang || undefined, {
		type: 'conjunction',
	}).format(sites);
}

/** Without a `toolId`, as in the editor, nothing they say is kept. */
export function siteDialogs(toolId?: string): SiteDecisions {
	return {
		async decideSites({ toolName, sites }, toolClosed) {
			const tool = escapeHtml(toolName);
			const answer = await askPermission(
				{
					title: m.sites_ask({ tool, sites: escapeHtml(sitesAsText(sites)) }),
					text: m.sites_ask_hint({ tool }),
					canAllowAlways: toolId !== undefined,
				},
				toolClosed,
			);
			if (answer === 'once') return 'allowedForNow';
			if (answer === null || toolId === undefined) return 'leftUndecided';
			const permission = answer === 'always' ? 'granted' : 'denied';
			const isSaved = await saveSitesPermission(toolId, sites, permission);
			return isSaved ? 'decided' : 'leftUndecided';
		},
	};
}
