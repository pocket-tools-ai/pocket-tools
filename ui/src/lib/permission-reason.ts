import { escapeHtml } from './html';
import { sentence } from './sentence';

/** As HTML, for a dialog: who or what is asked about, where its name says it all. */
export function permissionSubject({
	subject,
	iconUrl,
}: {
	subject: string;
	iconUrl: string;
}): string {
	return `<div class="permission-reason" data-testid="permission-reason"><img src="${escapeHtml(iconUrl)}" alt="" /><div><strong>${escapeHtml(subject)}</strong></div></div>`;
}

/** As HTML, for a dialog: what something is for, and with whom. */
export function permissionReason({
	reason,
	withWhom,
	iconUrl,
}: {
	reason: string;
	withWhom: string;
	iconUrl?: string;
}): string {
	const icon = iconUrl ? `<img src="${escapeHtml(iconUrl)}" alt="" />` : '';
	return `<div class="permission-reason" data-testid="permission-reason">${icon}<div><strong>${escapeHtml(sentence(reason))}</strong><small>${escapeHtml(withWhom)}</small></div></div>`;
}
