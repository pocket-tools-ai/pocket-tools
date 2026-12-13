/* global globalThis, location, Navigator */
// The app's own Framework7, for every tool at `./__framework7/framework7.js`.
// A tool started with it takes the app's look: the platform's theme, or the
// one chosen in the app, which the app puts in the tool's address; dark when
// the phone is; and the app's colour unless the tool gives its own.

// Tools run in a sandbox where even reading `navigator.serviceWorker` throws,
// and Framework7 reads it as it starts.
Object.defineProperty(Navigator.prototype, 'serviceWorker', {
	get: () => undefined,
});
// Only once the sandbox is made safe for it: an import would run first.
await import('./framework7-bundle.js');

const Bundled = globalThis.Framework7;
const APP_COLOUR = '#2f6f5e';
const theme = new URLSearchParams(location.search).get('theme') ?? 'auto';

export default class Framework7 extends Bundled {
	constructor(params = {}) {
		super({
			el: '#app',
			colors: { primary: APP_COLOUR },
			...params,
			theme,
			darkMode: 'auto',
		});
	}
}
