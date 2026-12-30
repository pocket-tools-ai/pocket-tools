/* global window, document, location, URL, HTMLAnchorElement, HTMLAreaElement, setTimeout, console */
// Runs in a tool's page before the tool's own code: its links to the web work
// as everywhere, but the app opens them, outside the tool, if the person lets
// it. The frame itself can go nowhere else.
(() => {
	const toolFolder = new URL('./', location.href).href;
	// Whole: where the frame has no origin, as on the web, a script has no
	// address of its own to import from.
	const toolApi = new URL('./__api.js', location.href).href;

	function outsideAddress(address) {
		let url;
		try {
			url = new URL(address, document.baseURI);
		} catch {
			return null;
		}
		const isOutside =
			/^https?:$/.test(url.protocol) && !url.href.startsWith(toolFolder);
		return isOutside ? url.href : null;
	}

	async function askAppToOpen(url) {
		try {
			const { openOutsideLink } = await import(toolApi);
			await openOutsideLink(url);
		} catch (error) {
			console.warn(`${url} was not opened:`, error);
		}
	}

	// The tool's code still sees, and says, whether it is prevented as if the
	// browser were to follow the link. Answers what it said.
	function keepFromLoadingInTheFrame(event) {
		event.preventDefault();
		let isPreventedByTool = false;
		Object.defineProperties(event, {
			preventDefault: { value: () => (isPreventedByTool = true) },
			defaultPrevented: { get: () => isPreventedByTool },
		});
		return () => isPreventedByTool;
	}

	// Else Framework7 looks for a page of the tool at that address.
	function keepFromFramework7sRouter(link) {
		link.classList.add('external');
	}

	// Seen before any code of the tool's, which may stop it on its way, and
	// opened after it all ran, which may have prevented it.
	window.addEventListener(
		'click',
		event => {
			const link = event
				.composedPath()
				.find(
					element =>
						element instanceof HTMLAnchorElement ||
						element instanceof HTMLAreaElement,
				);
			const url = link?.href ? outsideAddress(link.href) : null;
			if (!url) return;
			const isPreventedByTool = keepFromLoadingInTheFrame(event);
			keepFromFramework7sRouter(link);
			setTimeout(() => {
				if (!isPreventedByTool()) askAppToOpen(url);
			});
		},
		true,
	);

	window.open = (address = '') => {
		const url = outsideAddress(address);
		if (url) askAppToOpen(url);
		return null;
	};
})();
