import { renderSVG } from 'uqr';

/** HTML. Four white modules around the code are the quiet zone scanners expect. */
export const qrCode = (link: string) =>
	`<div class="copyable-qr" data-testid="copyable-qr">${renderSVG(link, { border: 4 })}</div>`;
