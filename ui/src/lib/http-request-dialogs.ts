import { mount, unmount } from 'svelte';

import HttpRequestDomains from './HttpRequestDomains.svelte';
import { commands } from './bindings';
import { doneOrAlert } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { askPermission } from './permission-dialog';
import { mutate } from './queries/client';
import type { DomainWithPurpose, HttpRequestDecisions } from './tool-api';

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
		async decideHttpRequestDomains(toolName, domainsWithPurpose, toolClosed) {
			const domains = domainsWithPurpose.map(({ domain }) => domain);
			const answer = await askPermission(
				{
					...question(escapeHtml(toolName), domainsWithPurpose),
					canAllowAlways: toolId !== undefined,
				},
				toolClosed,
			);
			if (answer === 'once') return { kept: [], allowedForNow: domains };
			const nothing = { kept: [], allowedForNow: [] };
			if (answer === null || toolId === undefined) return nothing;
			const isSaved = await saveHttpRequestDomainPermissions(
				toolId,
				answer === 'always' ? { granted: domains } : { denied: domains },
			);
			return isSaved ? { kept: domains, allowedForNow: [] } : nothing;
		},
	};
}

function question(tool: string, domains: DomainWithPurpose[]) {
	const isOne = domains.length === 1;
	return {
		title: isOne
			? m.http_requests_ask_one({ tool })
			: m.http_requests_ask_several({ tool }),
		text: m.http_requests_ask_purpose(),
		cssClass: 'http-requests-dialog',
		mountContent(target: HTMLElement) {
			const list = mount(HttpRequestDomains, { target, props: { domains } });
			const reassurance = document.createElement('div');
			reassurance.className = 'dialog-text';
			reassurance.innerHTML = m.http_requests_ask_hint({ tool });
			target.append(reassurance);
			return () => void unmount(list);
		},
	};
}
