import { commands } from './bindings';
import { installFromLink } from './links';

let isOpeningPasted = false;

/** As if the link pasted had been opened. Anything else is left alone. */
export async function openPastedToolLink(event: ClipboardEvent) {
	if (isOpeningPasted || isForAField(event.target)) return;
	const text = event.clipboardData?.getData('text/plain');
	if (!text) return;
	isOpeningPasted = true;
	try {
		const link = await commands.toolLinkInText(text);
		if (link) await installFromLink(link);
	} finally {
		isOpeningPasted = false;
	}
}

const isForAField = (target: EventTarget | null) =>
	target instanceof Element &&
	target.closest('input, textarea, [contenteditable]') !== null;
