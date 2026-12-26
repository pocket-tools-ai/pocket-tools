import { mdiContentCopy } from '@mdi/js';
import { f7 } from 'framework7-svelte';
import { renderSVG } from 'uqr';

import { toast } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';

interface LinkToShare {
	title: string;
	explanation: string;
	link: string;
	/** Of the system, which only a phone has. */
	openShareSheet: () => void;
}

/** Explains how to pass a link on, and offers to copy it and to scan it from
 * another device: in a dialog on a desktop, in a sheet from the bottom on a
 * phone, as each would have it. Copying closes it, and so does a tap
 * outside. */
export function showShareDialog(shared: LinkToShare) {
	if (f7.device.desktop) inDialog(shared);
	else inSheet(shared);
}

function qrCodeAndLink(link: string): string {
	// Four white modules around the code are the quiet zone scanners expect.
	return `<div class="copyable-qr" data-testid="copyable-qr">${renderSVG(link, { border: 4 })}</div><div class="copyable">
		<p class="copyable-text" data-testid="copyable-text">${escapeHtml(link)}</p>
		<a class="link icon-only" role="button" data-testid="copyable-copy" aria-label="${escapeHtml(m.copy())}">
			<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="${mdiContentCopy}" fill="currentColor" /></svg>
		</a>
	</div>`;
}

/** Copies the link when its button is tapped, and closes what it is in. */
function copyWhenTapped(
	el: HTMLElement | undefined,
	link: string,
	close: () => void,
) {
	el?.querySelector('[data-testid="copyable-copy"]')?.addEventListener(
		'click',
		async () => {
			try {
				await navigator.clipboard.writeText(link);
			} catch {
				// Stays open, so the text can be selected and copied by hand.
				return;
			}
			close();
			toast(m.copied());
		},
	);
}

function inDialog({ title, explanation, link }: LinkToShare) {
	const dialog = f7.dialog.create({
		title: escapeHtml(title),
		cssClass: 'copyable-dialog',
		text: escapeHtml(explanation),
		content: qrCodeAndLink(link),
		buttons: [],
		closeByBackdropClick: true,
		destroyOnClose: true,
	});
	copyWhenTapped(dialog.el, link, () => dialog.close());
	dialog.open();
}

function inSheet({ title, explanation, link, openShareSheet }: LinkToShare) {
	const sheet = f7.sheet.create({
		content: `<div class="sheet-modal copyable-sheet" data-testid="copyable-sheet">
			<div class="sheet-modal-inner">
				<div class="swipe-handler"></div>
				<div class="block">
					<h2 class="copyable-title">${escapeHtml(title)}</h2>
					<p class="copyable-explanation">${escapeHtml(explanation)}</p>
					${qrCodeAndLink(link)}
					<a class="button button-large button-round button-fill" role="button" data-share-sheet>${escapeHtml(m.tool_share_sheet())}</a>
				</div>
			</div>
		</div>`,
		backdrop: true,
		closeByBackdropClick: true,
		swipeToClose: true,
		push: false,
	});
	const close = () => sheet.close();
	copyWhenTapped(sheet.el, link, close);
	sheet.el
		?.querySelector('[data-share-sheet]')
		?.addEventListener('click', () => {
			close();
			openShareSheet();
		});
	sheet.on('closed', () => sheet.destroy());
	sheet.open();
}
