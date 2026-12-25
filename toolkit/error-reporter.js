/* global window, console, location, URL */
// Runs first in every page of a tool, wherever it is shown: what goes wrong
// in it is told to whoever shows it, with the stack, so that the person can
// have it fixed. The tool's own code never sees it.
(() => {
	// One broken thing tends to say so over and over.
	const MAX_REPORTS = 10;
	const MAX_MESSAGE = 1000;
	const MAX_STACK = 6000;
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
			// the window only while capturing.
			if (failed && failed !== window && failed.tagName) {
				const url = failed.src || failed.href || '';
				const tag = failed.tagName.toLowerCase();
				report('fileNotLoaded', `<${tag}> could not load ${inTool(url)}`, '');
				return;
			}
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
		report('unhandledRejection', messageOf(event.reason), event.reason?.stack);
	});

	// The tool API's own helpers, and many tools, tell of what failed only
	// this way.
	const consoleError = console.error.bind(console);
	console.error = (...args) => {
		const thrown = args.find(arg => arg instanceof Error);
		// Where it was called: its first line is this function.
		const here = String(new Error().stack ?? '')
			.split('\n')
			.filter(line => line.trim() !== 'Error');
		const stack = thrown?.stack ?? here.slice(1).join('\n');
		report('consoleError', args.map(messageOf).join(' '), stack);
		consoleError(...args);
	};
})();
