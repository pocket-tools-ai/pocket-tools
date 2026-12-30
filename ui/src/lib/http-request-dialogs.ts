import { type Permission, commands } from './bindings';
import { doneOrAlert } from './dialogs';
import globeUrl from './globe.svg';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { askPermission } from './permission-dialog';
import { permissionReason } from './permission-reason';
import { mutate } from './queries/client';
import type { HttpRequestDecisions } from './tool-api';

export function saveHttpRequestDomainPermission(
	toolId: string,
	domain: string,
	permission: Permission,
) {
	return doneOrAlert(m.permission_save_failed(), () =>
		mutate(commands.setHttpRequestDomainPermission(toolId, domain, permission)),
	);
}

/** Without a `toolId`, as in the editor, nothing they say is kept. */
export function httpRequestDialogs(toolId?: string): HttpRequestDecisions {
	return {
		async decideHttpRequestDomain({ toolName, domain, purpose }, toolClosed) {
			const answer = await askPermission(
				{
					title: m.http_requests_ask({ tool: escapeHtml(toolName) }),
					text: permissionReason({
						intro: m.http_requests_ask_purpose(),
						reason: purpose,
						withWhom: domain,
						iconUrl: globeUrl,
					}),
					laterIconUrl: commands.httpRequestDomainIcon(domain),
					canAllowAlways: toolId !== undefined,
				},
				toolClosed,
			);
			if (answer === 'once') return 'allowedForNow';
			if (answer === null || toolId === undefined) return 'leftUndecided';
			const isSaved = await saveHttpRequestDomainPermission(
				toolId,
				domain,
				answer === 'always' ? 'granted' : 'denied',
			);
			return isSaved ? 'decided' : 'leftUndecided';
		},
	};
}
