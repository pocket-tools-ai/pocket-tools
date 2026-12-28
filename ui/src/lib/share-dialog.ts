import { mdiCheck, mdiContentCopy, mdiShareVariant } from '@mdi/js';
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
	const { title, explanation, link } = shared;
	const content = f7.device.desktop
		? qrCodeAndLinkToCopy(link)
		: qrCodeLinkAndActions(link);
	const modal = showModal({ title, explanation, content });
	actOnTaps(modal, shared);
}

export type WhatToShare = 'with-data' | 'empty';

/** `undefined` if they close it without choosing. */
export function askWhetherToShareData(
	toolName: string,
): Promise<WhatToShare | undefined> {
	const modal = showModal({
		title: m.tool_share_data_question({ name: toolName }),
		content: `<div class="list list-strong list-dividers-ios inset-ios media-list share-actions"><ul>
			${choice('with-data', m.tool_share_with_data(), m.tool_share_with_data_explanation())}
			${choice('empty', m.tool_share_empty(), m.tool_share_empty_explanation())}
		</ul></div>`,
	});
	let chosen: WhatToShare | undefined;
	for (const what of ['with-data', 'empty'] as const) {
		modal.el
			?.querySelector(`[data-what="${what}"]`)
			?.addEventListener('click', () => {
				// Another row may pass under a second tap as it closes.
				chosen ??= what;
				modal.close();
			});
	}
	return new Promise(resolve => modal.onClosed(() => resolve(chosen)));
}

const choice = (
	what: WhatToShare,
	label: string,
	explanation: string,
) => `<li><a class="item-link item-content" role="button" data-what="${what}" data-testid="share-${what}">
		<div class="item-inner">
			<div class="item-title-row"><div class="item-title">${escapeHtml(label)}</div></div>
			<div class="item-text">${escapeHtml(explanation)}</div>
		</div>
	</a></li>`;

const icon = (path: string) =>
	`<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="${path}" fill="currentColor" /></svg>`;

function row(action: string, path: string, label: string): string {
	return `<li><a class="item-link item-content" role="button" data-action="${action}" data-testid="share-${action}">
		<div class="item-media">${icon(path)}</div>
		<div class="item-inner"><div class="item-title">${escapeHtml(label)}</div></div>
	</a></li>`;
}

// Four white modules around the code are the quiet zone scanners expect.
const qrCode = (link: string) =>
	`<div class="copyable-qr" data-testid="copyable-qr">${renderSVG(link, { border: 4 })}</div>`;

/** A computer has no share sheet: the link, and a button that copies it. */
function qrCodeAndLinkToCopy(link: string): string {
	return `${qrCode(link)}<div class="copyable">
		<p class="copyable-text" data-testid="copyable-text">${escapeHtml(link)}</p>
		<a class="link icon-only" role="button" data-action="copy" data-testid="share-copy" aria-label="${escapeHtml(m.copy_link())}">${icon(mdiContentCopy)}</a>
	</div>`;
}

/** On a phone, what can be done with the link, as rows. */
function qrCodeLinkAndActions(link: string): string {
	return `${qrCode(link)}
	<p class="copyable-text" data-testid="copyable-text">${escapeHtml(link)}</p>
	<div class="list list-strong list-dividers-ios inset-ios share-actions"><ul>
		${row('copy', mdiContentCopy, m.copy_link())}
		${row('share', mdiShareVariant, m.share_link())}
	</ul></div>`;
}

function actOnTaps(
	{ el, close }: ShownModal,
	{ link, openShareSheet }: LinkToShare,
) {
	const copy = el?.querySelector<HTMLElement>('[data-action="copy"]');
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
	el?.querySelector('[data-action="share"]')?.addEventListener('click', () => {
		close();
		openShareSheet();
	});
}

interface ShownModal {
	el?: HTMLElement;
	close: () => void;
	onClosed: (handler: () => void) => void;
}

interface ModalToShow {
	title: string;
	explanation?: string;
	/** HTML. */
	content: string;
}

const showModal = (modal: ModalToShow): ShownModal =>
	f7.device.desktop ? showDialog(modal) : showSheet(modal);

function showDialog({ title, explanation, content }: ModalToShow): ShownModal {
	const dialog = f7.dialog.create({
		title: escapeHtml(title),
		cssClass: 'copyable-dialog',
		text: explanation && escapeHtml(explanation),
		content,
		buttons: [],
		closeByBackdropClick: true,
		destroyOnClose: true,
	});
	dialog.open();
	return {
		el: dialog.el,
		close: () => dialog.close(),
		onClosed: handler => dialog.on('closed', handler),
	};
}

function showSheet({ title, explanation, content }: ModalToShow): ShownModal {
	const sheet = f7.sheet.create({
		content: `<div class="sheet-modal copyable-sheet" data-testid="copyable-sheet">
			<div class="sheet-modal-inner">
				<div class="swipe-handler"></div>
				<div class="block">
					<h2 class="copyable-title">${escapeHtml(title)}</h2>
					${explanation ? `<p class="copyable-explanation">${escapeHtml(explanation)}</p>` : ''}
					${content}
				</div>
			</div>
		</div>`,
		backdrop: true,
		closeByBackdropClick: true,
		swipeToClose: true,
		push: false,
	});
	sheet.on('closed', () => sheet.destroy());
	sheet.open();
	return {
		el: sheet.el,
		close: () => sheet.close(),
		onClosed: handler => sheet.on('closed', handler),
	};
}

const SHOWN_COPIED_MS = 1500;

/** Its icon turns into a tick for a moment. */
function showCopied(copy: HTMLElement) {
	const shownIcon = copy.querySelector('svg path');
	if (!shownIcon) return;
	const copyIcon = shownIcon.getAttribute('d') ?? '';
	shownIcon.setAttribute('d', mdiCheck);
	setTimeout(() => shownIcon.setAttribute('d', copyIcon), SHOWN_COPIED_MS);
}
