/* global window, location, URL */
// Runs first in a tool's page, wherever it is shown: what goes wrong in the
// tool's own code is told to whoever shows it, with the stack, so that the
// person can have it fixed. The tool's code never sees it.
//
// Only what the tool's code got wrong: an error it did not catch, a promise
// it left rejected, or one of its scripts or stylesheets that is not there.
// A call to the app that failed is the tool's to handle, so one it left
// rejected is its own mistake too. The browser's harmless complaints are
// nothing to fix.
(() => {
	// Said of layouts that settle in a second pass; nothing is wrong.
	const HARMLESS_MESSAGES = [/^ResizeObserver loop/];
	// A file as whoever changes the tool knows it: the page's files are in
	// ui/, whatever folder they are served from.
	const folder = new URL('./', location.href).href;
	// Without what comes after a page's address: it says where in the tool
	// the person is, which is theirs.
	const withToolPaths = text =>
		String(text ?? '')
			.split(folder)
			.join('ui/')
			.replace(/(ui\/[^\s?#:)]*)[?#][^\s:)]*/g, '$1');

	function report(kind, message, stack) {
		if (HARMLESS_MESSAGES.some(harmless => harmless.test(message))) return;
		// How much of it is kept is the app's to say: a tool can post these
		// itself, without this script.
		const error = {
			kind,
			message: withToolPaths(message),
			stack: withToolPaths(stack),
		};
		window.parent.postMessage({ toolApi: true, kind: 'pageError', error }, '*');
	}

	const describe = value => {
		if (value === undefined) return 'It gave no reason';
		if (value instanceof Error) return `${value.name}: ${value.message}`;
		if (typeof value === 'string') return value;
		try {
			return JSON.stringify(value);
		} catch {
			return String(value);
		}
	};

	window.addEventListener(
		'error',
		event => {
			const element = event.target;
			// A file that failed to load: it fires on the element, and reaches
			// the window only while capturing. An image may be a blob not
			// arrived yet; a script or a stylesheet is the tool's own.
			if (element && element !== window && element.tagName) {
				const tag = element.tagName.toLowerCase();
				const isStylesheet =
					tag === 'link' && element.relList?.contains('stylesheet');
				if (tag !== 'script' && !isStylesheet) return;
				const url = element.src || element.href || '';
				report(
					'fileNotLoaded',
					`<${tag}> could not load ${withToolPaths(url)}`,
					'',
				);
				return;
			}
			// A classic script's error, hidden where the frame has no origin,
			// as on the web: it says nothing to fix by.
			if (!event.error && !event.filename) return;
			const at = event.filename
				? `at ${event.filename}:${event.lineno}:${event.colno}`
				: '';
			report(
				'uncaught',
				event.error ? describe(event.error) : event.message,
				event.error?.stack || at,
			);
		},
		true,
	);

	window.addEventListener('unhandledrejection', event => {
		report('unhandledRejection', describe(event.reason), event.reason?.stack);
	});
})();
