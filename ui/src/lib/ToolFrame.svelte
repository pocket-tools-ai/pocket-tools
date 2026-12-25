<script lang="ts">
	import { isCommandError, messageOf } from './errors';
	import { type PageError, checkedPageError } from './page-errors';
	import { chosenTheme } from './theme';
	import type { ToolApi } from './tool-api';

	/** Shows the tool at `src`, at `route` inside it if given, and answers
	 * its calls with `api` once `ready` resolves: the tool loads, and can show
	 * that it does, before what answers it is there. `onRoute` hears where in
	 * it the person is each time the tool says, and `onPageError` what went
	 * wrong in its page. */
	let {
		api,
		ready = Promise.resolve(),
		src,
		route,
		onRoute,
		onPageError,
		frame = $bindable(),
	}: {
		api: ToolApi;
		ready?: Promise<unknown>;
		src: string;
		route?: string;
		onRoute?: (route: string) => void;
		onPageError?: (error: PageError) => void;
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

	/** What the tool sends: a call to answer, where in it the person is, or
	 * what went wrong in it. */
	type ToolMessage = { toolApi?: true } & (
		| ({ kind: 'call' } & ToolCall)
		| { kind: 'route'; route: unknown }
		| { kind: 'pageError'; error: unknown }
	);

	function answer(message: object) {
		// A sandboxed frame has no origin of its own to name as the target.
		frame?.contentWindow?.postMessage(message, '*');
	}

	// Only what the app refused may be the tool's doing, such as an operation
	// its rules don't allow. Anything else failed on the device or on the
	// way, or the person said no, and changing the tool would fix none of it.
	const couldBeTheToolsFault = (error: unknown) =>
		isCommandError(error) && error.kind === 'refused';

	async function answerCall({ id, method, args }: ToolCall) {
		try {
			await ready;
			const value = await api.call(method, args);
			answer({ kind: 'result', id, value });
		} catch (error) {
			const notTheToolsFault = !couldBeTheToolsFault(error);
			answer({ kind: 'result', id, error: messageOf(error), notTheToolsFault });
		}
	}

	function onMessage(event: MessageEvent<ToolMessage>) {
		if (event.source !== frame?.contentWindow || event.data.toolApi !== true) {
			return;
		}
		const message = event.data;
		if (message.kind === 'call') answerCall(message);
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

<!-- No allow-same-origin: the tool must not reach the shell or its storage.
     End-to-end builds allow it, and serve tools from the app's origin, only
     because WebKitGTK's driver can't enter the frame otherwise. -->
<iframe
	bind:this={frame}
	title="tool"
	data-testid="tool-frame"
	sandbox={import.meta.env.E2E_BUILD
		? 'allow-scripts allow-forms allow-same-origin'
		: 'allow-scripts allow-forms'}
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
