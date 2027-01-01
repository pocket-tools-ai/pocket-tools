<script lang="ts" module>
	export interface SharedFromTool {
		route: string | null;
		title: string | null;
	}
</script>

<script lang="ts">
	import { untrack } from 'svelte';

	import { messageOf } from './errors';
	import { type PageError, parsePageError } from './page-errors';
	import { chosenTheme } from './theme';
	import type { ToolEvent } from './tool-api';

	interface ToolAnswerer {
		call(
			method: string,
			args: unknown[],
			abandoned: AbortSignal,
		): Promise<unknown>;
		onEvent(tell: (event: ToolEvent) => void): () => void;
	}

	/** Calls wait for `ready`, so the tool loads before what answers it is there.
	 * Without `askForMicrophone`, the tool gets no microphone, without
	 * `onShare` it can't share, and without `onOutsideLink` its links to the web
	 * open nothing. */
	let {
		api,
		ready = Promise.resolve(),
		src,
		route,
		onRoute,
		onPageError,
		askForMicrophone,
		onShare,
		onOutsideLink,
		frame = $bindable(),
	}: {
		api: ToolAnswerer;
		ready?: Promise<unknown>;
		src: string;
		route?: string;
		onRoute?: (route: string) => void;
		onPageError?: (error: PageError) => void;
		askForMicrophone?: () => Promise<void>;
		onShare?: (shared: SharedFromTool) => Promise<void>;
		onOutsideLink?: (address: string) => Promise<void>;
		frame?: HTMLIFrameElement;
	} = $props();

	// Not reactive: going elsewhere in the tool must not load it again.
	const openedAt = untrack(() => route);

	// The frame shares none of the app's storage: the tool learns these from its
	// address. A look only when one was forced: otherwise the tool takes the
	// device's, as Framework7 does.
	const theme = chosenTheme();
	const themedSrc = $derived(
		`${src}?${new URLSearchParams({
			languages: navigator.languages.join(','),
			...(theme !== 'auto' ? { theme } : {}),
			...(openedAt ? { route: openedAt } : {}),
		})}`,
	);

	interface ToolCall {
		id: number;
		method: string;
		args: unknown[];
	}

	type ToolMessage = { toolApi?: true } & (
		| ({ kind: 'call' } & ToolCall)
		| { kind: 'abandon'; id: number }
		| { kind: 'microphone'; id: number }
		| ({ kind: 'share'; id: number } & SharedFromTool)
		| { kind: 'outsideLink'; id: number; url: unknown }
		| { kind: 'route'; route: unknown }
		| { kind: 'pageError'; error: unknown }
	);

	// A frame has these only if every frame around it does.
	const allowedInExternalPages = [
		'autoplay',
		'fullscreen',
		'picture-in-picture',
	];

	function sendToTool(message: object) {
		frame?.contentWindow?.postMessage(message, '*');
	}

	async function answerWith(id: number, work: () => Promise<unknown>) {
		try {
			sendToTool({ kind: 'result', id, value: await work() });
		} catch (error) {
			sendToTool({ kind: 'result', id, error: messageOf(error) });
		}
	}

	const abandoning = new Map<number, AbortController>();

	async function answerCall({ id, method, args }: ToolCall) {
		const abandoned = new AbortController();
		abandoning.set(id, abandoned);
		try {
			await ready;
			return await api.call(method, args, abandoned.signal);
		} finally {
			abandoning.delete(id);
		}
	}

	async function answerAboutMicrophone() {
		if (!askForMicrophone)
			throw new Error('there is no microphone where the tool is shown now');
		await askForMicrophone();
	}

	async function answerShare({ route, title }: SharedFromTool) {
		if (!onShare)
			throw new Error('nothing can be shared where the tool is shown now');
		await onShare({
			route: typeof route === 'string' ? route : null,
			title: typeof title === 'string' ? title : null,
		});
	}

	async function answerOutsideLink(address: unknown) {
		if (!onOutsideLink)
			throw new Error('no link opens where the tool is shown now');
		await onOutsideLink(String(address));
	}

	function onMessage(event: MessageEvent<ToolMessage>) {
		if (event.source !== frame?.contentWindow || event.data.toolApi !== true) {
			return;
		}
		const message = event.data;
		if (message.kind === 'call')
			answerWith(message.id, () => answerCall(message));
		if (message.kind === 'abandon') abandoning.get(message.id)?.abort();
		if (message.kind === 'microphone')
			answerWith(message.id, answerAboutMicrophone);
		if (message.kind === 'share')
			answerWith(message.id, () => answerShare(message));
		if (message.kind === 'outsideLink')
			answerWith(message.id, () => answerOutsideLink(message.url));
		if (message.kind === 'route' && typeof message.route === 'string') {
			onRoute?.(message.route);
		}
		if (message.kind === 'pageError') {
			const error = parsePageError(message.error);
			if (error) onPageError?.(error);
		}
	}

	$effect(() => {
		window.addEventListener('message', onMessage);
		const stopEvents = api.onEvent(sendToTool);
		return () => {
			window.removeEventListener('message', onMessage);
			stopEvents();
		};
	});
</script>

<!-- allow-same-origin: a frame with no origin gets no microphone. This one's is
     its own, which no other tool has nor the app, except in end-to-end builds:
     WebKitGTK's driver can't enter a frame of another origin. -->
<iframe
	bind:this={frame}
	title="tool"
	data-testid="tool-frame"
	sandbox="allow-scripts allow-forms allow-same-origin"
	allow={[
		...allowedInExternalPages,
		...(askForMicrophone ? ['microphone'] : []),
	].join('; ')}
	src={themedSrc}
></iframe>

<style>
	iframe {
		width: 100%;
		height: 100%;
		border: 0;
		display: block;
		/* Dark as the app while the tool loads. */
		background: var(--f7-page-bg-color, Canvas);
	}
</style>
