import { mdiContentCopy } from '@mdi/js';
import { f7 } from 'framework7-svelte';
import type { Dialog } from 'framework7/components/dialog';
import { renderSVG } from 'uqr';

import { toast } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';

interface Copyable {
	title: string;
	explanation: string;
	copyable: string;
	scannable?: boolean;
	buttons?: Dialog.DialogButton[];
}

/** Explains what to do with a piece of text and offers to copy it, and to
 * scan it from another device if it is `scannable`: in a dialog on a
 * desktop, in a sheet from the bottom on a phone, as each would have it.
 * Copying closes it, and so does a tap outside. */
export function offerToCopy(offer: Copyable) {
	if (f7.device.desktop) inDialog(offer);
	else inSheet(offer);
}

function body({ copyable, scannable = false }: Copyable): string {
	// Four white modules around the code are the quiet zone scanners expect.
	const qrCode = scannable
		? `<div class="copyable-qr" data-testid="copyable-qr">${renderSVG(copyable, { border: 4 })}</div>`
		: '';
	return `${qrCode}<div class="copyable">
		<p class="copyable-text" data-testid="copyable-text">${escapeHtml(copyable)}</p>
		<a class="link icon-only" role="button" data-testid="copyable-copy" aria-label="${escapeHtml(m.copy())}">
			<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="${mdiContentCopy}" fill="currentColor" /></svg>
		</a>
	</div>`;
}

/** Copies the text when its button is tapped, and closes what it is in. */
function copyFrom(
	el: HTMLElement | undefined,
	copyable: string,
	close: () => void,
) {
	el?.querySelector('[data-testid="copyable-copy"]')?.addEventListener(
		'click',
		async () => {
			try {
				await navigator.clipboard.writeText(copyable);
			} catch {
				// Stays open, so the text can be selected and copied by hand.
				return;
			}
			close();
			toast(m.copied());
		},
	);
}

function inDialog(offer: Copyable) {
	const dialog = f7.dialog.create({
		title: escapeHtml(offer.title),
		cssClass: 'copyable-dialog',
		text: escapeHtml(offer.explanation),
		content: body(offer),
		buttons: offer.buttons ?? [],
		closeByBackdropClick: true,
		destroyOnClose: true,
	});
	copyFrom(dialog.el, offer.copyable, () => dialog.close());
	dialog.open();
}

function inSheet(offer: Copyable) {
	const buttons = (offer.buttons ?? [])
		.map(
			(button, at) =>
				`<a class="button button-large button-round ${button.strong ? 'button-fill' : 'button-tonal'}" role="button" data-button="${at}">${escapeHtml(button.text ?? '')}</a>`,
		)
		.join('');
	const sheet = f7.sheet.create({
		content: `<div class="sheet-modal copyable-sheet" data-testid="copyable-sheet">
			<div class="sheet-modal-inner">
				<div class="swipe-handler"></div>
				<div class="block">
					<h2 class="copyable-title">${escapeHtml(offer.title)}</h2>
					<p class="copyable-explanation">${escapeHtml(offer.explanation)}</p>
					${body(offer)}
					${buttons}
				</div>
			</div>
		</div>`,
		backdrop: true,
		closeByBackdropClick: true,
		swipeToClose: true,
		push: false,
	});
	const close = () => sheet.close();
	copyFrom(sheet.el, offer.copyable, close);
	sheet.el?.querySelectorAll<HTMLElement>('[data-button]').forEach(el => {
		el.addEventListener('click', event => {
			const button = offer.buttons?.[Number(el.dataset.button)];
			close();
			button?.onClick?.(undefined as never, event as never);
		});
	});
	sheet.on('closed', () => sheet.destroy());
	sheet.open();
}
