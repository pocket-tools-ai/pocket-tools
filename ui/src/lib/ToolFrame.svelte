<script lang="ts">
	import { messageOf } from './errors';
	import { type PageError, checkedPageError } from './page-errors';
	import { chosenTheme } from './theme';
	import type { ToolApi } from './tool-api';

	/** Shows the tool at `src`, at `route` inside it if given, and answers
	 * its calls with `api` once `ready` resolves: the tool loads, and can show
	 * that it does, before what answers it is there. `onRoute` hears where in
	 * it the person is each time the tool says, and `onPageError` what went
	 * wrong in its page. `askForMicrophone` resolves once the person lets the
	 * tool use it and its next request will get it: without one, it gets
	 * none. */
	let {
		api,
		ready = Promise.resolve(),
		src,
		route,
		onRoute,
		onPageError,
		askForMicrophone,
		frame = $bindable(),
	}: {
		api: ToolApi;
		ready?: Promise<unknown>;
		src: string;
		route?: string;
		onRoute?: (route: string) => void;
		onPageError?: (error: PageError) => void;
		askForMicrophone?: () => Promise<void>;
		frame?: HTMLIFrameElement;
	} = $props();

	// The frame keeps none of the app's storage, so a tool that follows the
	// look chosen in the app learns it from its address, and so does one
	// opened from a notification where it opens.
	const themedSrc = $derived(
		`${src}?${new URLSearchParams({
			theme: chosenTheme(),
			...(route ? { route } : {}),
		})}`,
	);

	interface ToolCall {
		id: number;
		method: string;
		args: unknown[];
	}

	/** What the tool sends: a call to answer, that it wants the microphone,
	 * where in it the person is, or what went wrong in it. */
	type ToolMessage = { toolApi?: true } & (
		| ({ kind: 'call' } & ToolCall)
		| { kind: 'microphone'; id: number }
		| { kind: 'route'; route: unknown }
		| { kind: 'pageError'; error: unknown }
	);

	function answer(message: object) {
		frame?.contentWindow?.postMessage(message, '*');
	}

	async function answerWith(id: number, work: () => Promise<unknown>) {
		try {
			answer({ kind: 'result', id, value: await work() });
		} catch (error) {
			answer({ kind: 'result', id, error: messageOf(error) });
		}
	}

	async function answerCall({ method, args }: ToolCall) {
		await ready;
		return api.call(method, args);
	}

	async function answerAboutMicrophone() {
		if (!askForMicrophone)
			throw new Error('there is no microphone where the tool is shown now');
		await askForMicrophone();
	}

	function onMessage(event: MessageEvent<ToolMessage>) {
		if (event.source !== frame?.contentWindow || event.data.toolApi !== true) {
			return;
		}
		const message = event.data;
		if (message.kind === 'call')
			answerWith(message.id, () => answerCall(message));
		if (message.kind === 'microphone')
			answerWith(message.id, answerAboutMicrophone);
		if (message.kind === 'route' && typeof message.route === 'string') {
			onRoute?.(message.route);
		}
		if (message.kind === 'pageError') {
			const error = checkedPageError(message.error);
			if (error) onPageError?.(error);
		}
	}

	$effect(() => {
		window.addEventListener('message', onMessage);
		const stopEphemeral = api.onEphemeral(message =>
			answer({ kind: 'ephemeral', message }),
		);
		const stopNewOperations = api.onNewOperations(grown =>
			answer({ kind: 'newOperations', grown }),
		);
		const stopMembersChanged = api.onMembersChanged(topicId =>
			answer({ kind: 'membersChanged', topicId }),
		);
		return () => {
			window.removeEventListener('message', onMessage);
			stopEphemeral();
			stopNewOperations();
			stopMembersChanged();
		};
	});
</script>

<!-- allow-same-origin gives the tool the origin of its own address, which no
     other tool has nor the app: without one the browser lets it use no
     microphone. End-to-end builds serve tools from the app's origin, only
     because WebKitGTK's driver can't enter the frame otherwise. -->
<iframe
	bind:this={frame}
	title="tool"
	data-testid="tool-frame"
	sandbox="allow-scripts allow-forms allow-same-origin"
	allow={askForMicrophone ? 'microphone' : undefined}
	src={themedSrc}
></iframe>

<style>
	iframe {
		width: 100%;
		height: 100%;
		border: 0;
		display: block;
		/* Dark as the app while the tool loads, or if it shows nothing. */
		background: var(--f7-page-bg-color, Canvas);
	}
</style>
