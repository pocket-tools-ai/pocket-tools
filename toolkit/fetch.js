/* global window, location, URL, Request, Response, Headers */
// Runs in a tool's page before the tool's own code, so that any library finds
// it: `fetch` works as everywhere, but what goes to the internet is sent by
// the app, to the external domains in the tool's manifest.json that the person lets.
// The tool's own files are fetched as always.
(() => {
	const fetchFile = window.fetch.bind(window);
	// Whole: where the frame has no origin, as on the web, a script has no
	// address of its own to import from.
	const toolApi = new URL('./__api.js', location.href).href;
	const STATUSES_WITH_NO_BODY = [204, 205, 304];

	const goesToTheInternet = url =>
		/^https?:$/.test(url.protocol) && url.origin !== location.origin;

	// A `Request` drops headers that a page can't usually send, such as
	// `Cookie`: those given on their own are kept as they are.
	async function describeRequest(input, init) {
		const request = input instanceof window.Request ? input : undefined;
		const headers = new Headers(init.headers ?? request?.headers);
		const body = init.body ?? request?.body;
		let bytes = null;
		if (body !== undefined && body !== null) {
			const encoded =
				init.body === undefined || init.body === null
					? request.clone()
					: new Response(init.body);
			const type = encoded.headers.get('content-type');
			if (type && !headers.has('content-type'))
				headers.set('content-type', type);
			bytes = new Uint8Array(await encoded.arrayBuffer());
		}
		return {
			method: init.method ?? request?.method ?? 'GET',
			headers: [...headers],
			body: bytes,
		};
	}

	function toResponse({ url, status, statusText, headers, body }, askedUrl) {
		const hasNoBody = STATUSES_WITH_NO_BODY.includes(status);
		const response = new Response(hasNoBody ? null : body, {
			status,
			statusText,
			headers,
		});
		Object.defineProperties(response, {
			url: { value: url },
			redirected: { value: url !== askedUrl },
		});
		return response;
	}

	// One already on its way still arrives; one that waits for the person is
	// never sent.
	function untilAborted(signal, work) {
		if (!signal) return work;
		return new Promise((resolve, reject) => {
			const abort = () => reject(signal.reason);
			signal.addEventListener('abort', abort, { once: true });
			work
				.then(resolve, reject)
				.finally(() => signal.removeEventListener('abort', abort));
		});
	}

	// Where in the tool it was called, not where its answer arrived.
	function failure(error, calledFrom) {
		// What `fetch` rejects with, which libraries look for.
		const failed = new TypeError(error.message, { cause: error });
		const toolStackLines = String(calledFrom.stack ?? '')
			.split('\n')
			.filter(
				line =>
					line.trim() &&
					line.trim() !== 'Error' &&
					!line.includes('__fetch.js'),
			);
		failed.stack = [`TypeError: ${error.message}`, ...toolStackLines].join(
			'\n',
		);
		return failed;
	}

	async function fetchFromInternet(url, input, init, signal, calledFrom) {
		const request = await describeRequest(input, init);
		const { sendHttpRequest } = await import(toolApi);
		try {
			signal?.throwIfAborted();
			const answer = await sendHttpRequest(
				{ url: url.href, ...request },
				signal,
			);
			return toResponse(answer, url.href);
		} catch (error) {
			throw failure(error, calledFrom);
		}
	}

	window.fetch = async (input, options) => {
		const init = options ?? {};
		const address = input instanceof window.Request ? input.url : input;
		const url = new URL(address, window.document.baseURI);
		if (!goesToTheInternet(url)) return fetchFile(input, init);
		const signal = init.signal ?? input.signal;
		signal?.throwIfAborted();
		return untilAborted(
			signal,
			fetchFromInternet(url, input, init, signal, new Error()),
		);
	};
})();
