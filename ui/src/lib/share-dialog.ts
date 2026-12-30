import { mdiCheck, mdiContentCopy } from '@mdi/js';
import { f7 } from 'framework7-svelte';

import { toast } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { qrCode } from './qr-code';

interface LinkToShare {
	title: string;
	explanation: string;
	link: string;
}

/** On a computer, which has no share sheet: the link, and a button that copies
 * it. */
export function showShareDialog({ title, explanation, link }: LinkToShare) {
	const dialog = f7.dialog.create({
		title: escapeHtml(title),
		cssClass: 'copyable-dialog',
		text: escapeHtml(explanation),
		content: `${qrCode(link)}<div class="copyable">
			<p class="copyable-text" data-testid="copyable-text">${escapeHtml(link)}</p>
			<a class="link icon-only" role="button" data-action="copy" data-testid="share-copy" aria-label="${escapeHtml(m.copy_link())}">${icon(mdiContentCopy)}</a>
		</div>`,
		buttons: [],
		closeByBackdropClick: true,
		destroyOnClose: true,
	});
	dialog.open();
	const copy = dialog.el?.querySelector<HTMLElement>('[data-action="copy"]');
	copy?.addEventListener('click', async () => {
		try {
			await navigator.clipboard.writeText(link);
		} catch {
			// The text can still be selected and copied by hand.
			return;
		}
		// It stays open: it may be shown as a QR code next, or copied again.
		showCopied(copy);
		toast(m.copied());
	});
}

const icon = (path: string) =>
	`<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="${path}" fill="currentColor" /></svg>`;

const SHOWN_COPIED_MS = 1500;

/** Its icon turns into a tick for a moment. */
function showCopied(copy: HTMLElement) {
	const shownIcon = copy.querySelector('svg path');
	if (!shownIcon) return;
	const copyIcon = shownIcon.getAttribute('d') ?? '';
	shownIcon.setAttribute('d', mdiCheck);
	setTimeout(() => shownIcon.setAttribute('d', copyIcon), SHOWN_COPIED_MS);
}
