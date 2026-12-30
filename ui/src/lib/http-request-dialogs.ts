import { mount, unmount } from 'svelte';

import HttpRequestDomains from './HttpRequestDomains.svelte';
import { commands } from './bindings';
import { doneOrAlert } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { askPermission } from './permission-dialog';
import { mutate } from './queries/client';
import type { HttpRequestDecisions } from './tool-api';

export function saveHttpRequestDomainPermissions(
	toolId: string,
	{ granted = [], denied = [] }: { granted?: string[]; denied?: string[] },
) {
	return doneOrAlert(m.permission_save_failed(), () =>
		mutate(commands.setHttpRequestDomainPermissions(toolId, granted, denied)),
	);
}

/** Without a `toolId`, as in the editor, nothing they say is kept. */
export function httpRequestDialogs(toolId?: string): HttpRequestDecisions {
	return {
		async decideHttpRequestDomains(toolName, domains, toolClosed) {
			let chosen = domains;
			const answer = await askPermission(
				{
					...question(escapeHtml(toolName), domains, domainsChosen => {
						chosen = domainsChosen;
					}),
					canAllowAlways: toolId !== undefined,
				},
				toolClosed,
			);
			if (answer === 'once') return { kept: [], allowedForNow: chosen };
			const nothing = { kept: [], allowedForNow: [] };
			if (answer === null || toolId === undefined) return nothing;
			const granted = answer === 'always' ? chosen : [];
			const denied = domains.filter(domain => !granted.includes(domain));
			const isSaved = await saveHttpRequestDomainPermissions(toolId, {
				granted,
				denied,
			});
			return isSaved ? { kept: domains, allowedForNow: [] } : nothing;
		},
	};
}

function question(
	tool: string,
	domains: string[],
	onChoose: (domains: string[]) => void,
) {
	const text = m.http_requests_ask_hint();
	if (domains.length === 1) {
		const [domain] = domains;
		return { title: m.http_requests_ask_one({ tool, domain }), text };
	}
	return {
		title: m.http_requests_ask_several({ tool }),
		text,
		cssClass: 'http-requests-dialog',
		mountContent(
			target: HTMLElement,
			setCanAllow: (canAllow: boolean) => void,
		) {
			const list = mount(HttpRequestDomains, {
				target,
				props: {
					domains,
					onChoose(chosen: string[]) {
						onChoose(chosen);
						setCanAllow(chosen.length > 0);
					},
				},
			});
			return () => void unmount(list);
		},
	};
}
