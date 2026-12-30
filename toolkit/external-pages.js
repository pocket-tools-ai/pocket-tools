/* global window, document, location, URL, MutationObserver, CustomEvent */
// Runs in a tool's page before the tool's own code. A tool shows a page of
// another domain with an `<iframe>`, as any page does. Its policy lets no
// such frame load, so this gives the frame, in place of the page's address,
// one of the app's that shows it, once the person lets the tool connect there.
(() => {
	// What this last gave each frame as its `src`: any other is the tool's.
	const given = new WeakMap();
	const newestOpening = new WeakMap();

	function externalUrl(src) {
		const url = URL.canParse(src, document.baseURI)
			? new URL(src, document.baseURI)
			: undefined;
		const isExternal =
			url && /^https?:$/.test(url.protocol) && url.origin !== location.origin;
		return isExternal ? url.href : undefined;
	}

	function give(frame, src) {
		given.set(frame, src);
		frame.setAttribute('src', src);
	}

	async function openExternalPageIn(frame, url) {
		const opening = {};
		newestOpening.set(frame, opening);
		// The tool may have changed the frame's page while the person decided.
		const isNewest = () => newestOpening.get(frame) === opening;
		give(frame, 'about:blank');
		try {
			const { openExternalPage } = await import('./__api.js');
			const address = await openExternalPage(url);
			if (isNewest()) give(frame, address);
		} catch (error) {
			if (!isNewest()) return;
			frame.dispatchEvent(
				new CustomEvent('externalpagerefused', {
					detail: { url, message: error.message },
				}),
			);
		}
	}

	function lookAt(frame) {
		const src = frame.getAttribute('src');
		if (src === null || src === given.get(frame)) return;
		newestOpening.delete(frame);
		const url = externalUrl(src);
		if (url) openExternalPageIn(frame, url);
	}

	new MutationObserver(mutations => {
		const frames = new Set();
		for (const { type, target, addedNodes } of mutations) {
			if (type === 'attributes') {
				if (target instanceof window.HTMLIFrameElement) frames.add(target);
				continue;
			}
			for (const node of addedNodes) {
				if (node instanceof window.HTMLIFrameElement) frames.add(node);
				for (const frame of node.querySelectorAll?.('iframe') ?? [])
					frames.add(frame);
			}
		}
		for (const frame of frames) lookAt(frame);
	}).observe(document, {
		childList: true,
		subtree: true,
		attributes: true,
		attributeFilter: ['src'],
	});
})();
