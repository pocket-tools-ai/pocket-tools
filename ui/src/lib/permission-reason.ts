import { escapeHtml } from './html';
import { sentence } from './sentence';

/** As HTML, for a dialog: what something is for, and with whom. */
export function permissionReason({
	intro = '',
	reason,
	withWhom,
	iconUrl,
}: {
	intro?: string;
	reason: string;
	withWhom: string;
	iconUrl?: string;
}): string {
	const icon = iconUrl ? `<img src="${escapeHtml(iconUrl)}" alt="" />` : '';
	return `${escapeHtml(intro)}<div class="permission-reason" data-testid="permission-reason">${icon}<div><strong>${escapeHtml(sentence(reason))}</strong><small>${escapeHtml(withWhom)}</small></div></div>`;
}
