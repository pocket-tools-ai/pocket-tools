import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createContext, runInContext } from 'node:vm';

const PROBE = readFileSync(
	new URL('../../toolkit/render-probe.js', import.meta.url),
	'utf8',
);

type Listener = (event: object) => void;

/** A page at `href` with the probe in it, as far as it takes to hear what
 * went wrong. */
function probedPage(href: string) {
	const listeners: Record<string, Listener> = {};
	const timers: (() => void)[] = [];
	const reports: { errors: { at: string; message: string }[] }[] = [];
	const page = createContext({
		URL,
		console: { error() {} },
		document: { readyState: 'loading' },
		setTimeout: (work: () => void) => timers.push(work),
	});
	runInContext('globalThis.window = globalThis', page);
	Object.assign(page, {
		location: { href },
		addEventListener: (kind: string, listener: Listener) =>
			(listeners[kind] = listener),
		parent: {
			postMessage: (message: { report: (typeof reports)[number] }) =>
				reports.push(message.report),
		},
	});
	runInContext(PROBE, page);
	return {
		run: (code: string) => runInContext(code, page),
		fail: (event: object) => listeners.error(event),
		errors() {
			timers.forEach(work => work());
			return reports[0].errors;
		},
	};
}

for (const folder of [
	'tool://some-editor.render.localhost/',
	'http://tool.some-editor.render.localhost/',
	'tauri://localhost/__tools/some-editor.render/',
])
	test(`an error in ${folder} is told at the tool's own file`, () => {
		const page = probedPage(`${folder}index.html?theme=ios`);
		page.fail({
			filename: `${folder}lib/app.js?v=1`,
			lineno: 12,
			message: 'x is not defined',
		});
		assert.equal(page.errors()[0].at, 'ui/lib/app.js:12');
	});

test('a tool that keeps its data in the browser fails its check', () => {
	const page = probedPage('tool://some-editor.render.localhost/index.html');
	for (const storage of ['localStorage', 'sessionStorage', 'indexedDB'])
		assert.throws(() => page.run(storage), /goes in operations/);
});

test('what a page logs as an error is noted, and still logged', () => {
	const page = probedPage('tool://some-editor.render.localhost/index.html');
	page.run(`console.error('could not save', { id: 1 })`);
	assert.equal(page.errors()[0].message, 'could not save {"id":1}');
});
