/* global window, location, URL */
// Runs first in a tool's page, wherever it is shown: what goes wrong in the
// tool's own code is told to whoever shows it, with the stack, so that the
// person can have it fixed. The tool's code never sees it.
//
// Only what the tool's code got wrong: an error it did not catch, a promise
// it left rejected, or one of its scripts or stylesheets that is not there.
// What the app or the network failed at, and the browser's own harmless
// complaints, are the tool's to show if it wants, and nothing to fix.
(() => {
	// One broken thing tends to say so over and over.
	const MAX_REPORTS = 10;
	const MAX_MESSAGE = 1000;
	const MAX_STACK = 6000;
	// Said of layouts that settle in a second pass; nothing is wrong.
	const HARMLESS = [/^ResizeObserver loop/];
	let reported = 0;

	// A file as whoever changes the tool knows it: the page's files are in
	// ui/, whatever folder they are served from.
	const folder = new URL('./', location.href).href;
	const inTool = text =>
		String(text ?? '')
			.split(folder)
			.join('ui/');

	function report(kind, message, stack) {
		if (reported >= MAX_REPORTS) return;
		if (HARMLESS.some(harmless => harmless.test(message))) return;
		reported += 1;
		const error = {
			kind,
			message: inTool(message).slice(0, MAX_MESSAGE),
			stack: inTool(stack).slice(0, MAX_STACK),
		};
		window.parent.postMessage({ toolApi: true, kind: 'pageError', error }, '*');
	}

	const messageOf = value => {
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
			const failed = event.target;
			// A file that failed to load: it fires on the element, and reaches
			// the window only while capturing. An image may be a blob not
			// arrived yet; a script or a stylesheet is the tool's own.
			if (failed && failed !== window && failed.tagName) {
				const tag = failed.tagName.toLowerCase();
				const isStylesheet = tag === 'link' && failed.rel === 'stylesheet';
				if (tag !== 'script' && !isStylesheet) return;
				const url = failed.src || failed.href || '';
				report('fileNotLoaded', `<${tag}> could not load ${inTool(url)}`, '');
				return;
			}
			// A classic script's error, which the frame's lack of an origin
			// hides: it says nothing to fix by.
			if (!event.error && !event.filename) return;
			const at = event.filename
				? `at ${event.filename}:${event.lineno}:${event.colno}`
				: '';
			report(
				'uncaught',
				event.error ? messageOf(event.error) : event.message,
				event.error?.stack || at,
			);
		},
		true,
	);

	window.addEventListener('unhandledrejection', event => {
		// The tool API marks a call that failed on the device or on the way,
		// or that the person said no to.
		if (event.reason?.notTheTools) return;
		report('unhandledRejection', messageOf(event.reason), event.reason?.stack);
	});
})();
