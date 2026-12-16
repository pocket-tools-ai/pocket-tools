<script lang="ts">
	import { messageOf } from './errors';
	import { chosenTheme } from './theme';
	import type { ToolApi } from './tool-api';

	/** Shows the tool at `src`, at `route` inside it if given, and answers
	 * its calls with `api`. */
	let {
		api,
		src,
		route,
		frame = $bindable(),
	}: {
		api: ToolApi;
		src: string;
		route?: string;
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

	interface ToolMessage {
		toolApi?: true;
		kind: 'call';
		id: number;
		method: string;
		args: unknown[];
	}

	function answer(message: object) {
		// A sandboxed frame has no origin of its own to name as the target.
		frame?.contentWindow?.postMessage(message, '*');
	}

	async function answerCall({ id, method, args }: ToolMessage) {
		try {
			const value = await api.call(method, args);
			answer({ kind: 'result', id, value });
		} catch (error) {
			answer({ kind: 'result', id, error: messageOf(error) });
		}
	}

	function onMessage(event: MessageEvent<ToolMessage>) {
		if (event.source !== frame?.contentWindow || event.data.toolApi !== true) {
			return;
		}
		if (event.data.kind === 'call') answerCall(event.data);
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
