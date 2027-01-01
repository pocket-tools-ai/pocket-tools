import { type Permission, commands } from './bindings';
import { doneOrAlert } from './dialogs';
import globeUrl from './globe.svg';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { askPermission } from './permission-dialog';
import { permissionReason } from './permission-reason';
import { mutate } from './queries/client';
import type { ExternalDomainDecisions } from './tool-api';

export function saveExternalDomainPermission(
	toolId: string,
	domain: string,
	permission: Permission,
) {
	return doneOrAlert(m.permission_save_failed(), () =>
		mutate(commands.setExternalDomainPermission(toolId, domain, permission)),
	);
}

/** Without a `toolId`, as in the editor, nothing they say is kept. */
export function externalDomainDialogs(
	toolId?: string,
): ExternalDomainDecisions {
	return {
		async decideExternalDomain({ toolName, domain, purpose }, toolClosed) {
			const answer = await askPermission(
				{
					title: m.external_domain_ask({ tool: escapeHtml(toolName) }),
					text: permissionReason({
						reason: purpose,
						withWhom: domain,
						iconUrl: globeUrl,
					}),
					laterIconUrl: commands.externalDomainIcon(domain),
					canAllowAlways: toolId !== undefined,
				},
				toolClosed,
			);
			if (answer === 'once') return 'allowedForNow';
			if (answer === null || toolId === undefined) return 'leftUndecided';
			const isSaved = await saveExternalDomainPermission(
				toolId,
				domain,
				answer === 'always' ? 'granted' : 'denied',
			);
			return isSaved ? 'decided' : 'leftUndecided';
		},
	};
}
