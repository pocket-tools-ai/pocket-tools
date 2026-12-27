import { mdiContentCopy, mdiShareVariant } from '@mdi/js';
import { f7 } from 'framework7-svelte';
import { renderSVG } from 'uqr';

import { toast } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';

interface LinkToShare {
	title: string;
	explanation: string;
	link: string;
	openShareSheet: () => void;
}

export function showShareDialog(shared: LinkToShare) {
	if (f7.device.desktop) inDialog(shared);
	else inSheet(shared);
}

const icon = (path: string) =>
	`<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="${path}" fill="currentColor" /></svg>`;

function row(action: string, path: string, label: string): string {
	return `<li><a class="item-link item-content" role="button" data-action="${action}" data-testid="share-${action}">
		<div class="item-media">${icon(path)}</div>
		<div class="item-inner"><div class="item-title">${escapeHtml(label)}</div></div>
	</a></li>`;
}

/** Sharing it otherwise is only where the system has a share sheet: a phone. */
function qrCodeLinkAndActions(link: string, canShare: boolean): string {
	// Four white modules around the code are the quiet zone scanners expect.
	return `<div class="copyable-qr" data-testid="copyable-qr">${renderSVG(link, { border: 4 })}</div>
	<p class="copyable-text" data-testid="copyable-text">${escapeHtml(link)}</p>
	<div class="list list-strong list-dividers-ios inset-ios share-actions"><ul>
		${row('copy', mdiContentCopy, m.copy_link())}
		${canShare ? row('share', mdiShareVariant, m.share_link()) : ''}
	</ul></div>`;
}

function actOnTaps(
	el: HTMLElement | undefined,
	{ link, openShareSheet }: LinkToShare,
	close: () => void,
) {
	el?.querySelector('[data-action="copy"]')?.addEventListener(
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
	el?.querySelector('[data-action="share"]')?.addEventListener('click', () => {
		close();
		openShareSheet();
	});
}

function inDialog(shared: LinkToShare) {
	const { title, explanation, link } = shared;
	const dialog = f7.dialog.create({
		title: escapeHtml(title),
		cssClass: 'copyable-dialog',
		text: escapeHtml(explanation),
		content: qrCodeLinkAndActions(link, false),
		buttons: [],
		closeByBackdropClick: true,
		destroyOnClose: true,
	});
	actOnTaps(dialog.el, shared, () => dialog.close());
	dialog.open();
}

function inSheet(shared: LinkToShare) {
	const { title, explanation, link } = shared;
	const sheet = f7.sheet.create({
		content: `<div class="sheet-modal copyable-sheet" data-testid="copyable-sheet">
			<div class="sheet-modal-inner">
				<div class="swipe-handler"></div>
				<div class="block">
					<h2 class="copyable-title">${escapeHtml(title)}</h2>
					<p class="copyable-explanation">${escapeHtml(explanation)}</p>
					${qrCodeLinkAndActions(link, true)}
				</div>
			</div>
		</div>`,
		backdrop: true,
		closeByBackdropClick: true,
		swipeToClose: true,
		push: false,
	});
	actOnTaps(sheet.el, shared, () => sheet.close());
	sheet.on('closed', () => sheet.destroy());
	sheet.open();
}
