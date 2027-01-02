// Tools run in a sandbox where even reading `navigator.serviceWorker` throws,
// and Framework7 reads it while starting up.
Object.defineProperty(Navigator.prototype, 'serviceWorker', {
	get: () => undefined,
});
