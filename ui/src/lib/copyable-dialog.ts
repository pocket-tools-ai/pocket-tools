import { mdiContentCopy } from '@mdi/js';
import { f7 } from 'framework7-svelte';
import type { Dialog } from 'framework7/components/dialog';
import { renderSVG } from 'uqr';

import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';

/** Explains what to do with a piece of text and offers to copy it, and to
 * scan it from another device if it is `scannable`. Copying closes it, and so
 * does a tap outside. */
export function offerToCopy({
	title,
	explanation,
	copyable,
	scannable = false,
	buttons = [],
}: {
	title: string;
	explanation: string;
	copyable: string;
	scannable?: boolean;
	buttons?: Dialog.DialogButton[];
}) {
	// Four white modules around the code are the quiet zone scanners expect.
	const qrCode = scannable
		? `<div class="copyable-qr" data-testid="copyable-qr">${renderSVG(copyable, { border: 4 })}</div>`
		: '';
	const dialog = f7.dialog.create({
		title: escapeHtml(title),
		cssClass: 'copyable-dialog',
		text: escapeHtml(explanation),
		content: `${qrCode}<div class="copyable">
			<p class="copyable-text" data-testid="copyable-text">${escapeHtml(copyable)}</p>
			<a class="link icon-only" role="button" data-testid="copyable-copy" aria-label="${escapeHtml(m.copy())}">
				<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="${mdiContentCopy}" fill="currentColor" /></svg>
			</a>
		</div>`,
		buttons,
		closeByBackdropClick: true,
		destroyOnClose: true,
	});
	dialog.el
		?.querySelector('[data-testid="copyable-copy"]')
		?.addEventListener('click', async () => {
			try {
				await navigator.clipboard.writeText(copyable);
			} catch {
				// Stays open, so the text can be selected and copied by hand.
				return;
			}
			dialog.close();
			f7.toast.show({ text: m.copied(), closeTimeout: 2000 });
		});
	dialog.open();
}
