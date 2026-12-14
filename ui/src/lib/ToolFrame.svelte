<script lang="ts">
	import { chosenTheme } from './theme';
	import type { ToolApi } from './tool-api';

	/** Shows the tool at `src`, and answers its calls with `api`. */
	let {
		api,
		src,
		frame = $bindable(),
	}: { api: ToolApi; src: string; frame?: HTMLIFrameElement } = $props();

	// The frame keeps none of the app's storage, so the app's Framework7 in
	// the tool learns the chosen look from its address.
	const themedSrc = $derived(`${src}?theme=${chosenTheme()}`);

	const stopUpdates = new Map<number, () => void>();

	interface ToolMessage {
		toolApi?: true;
		kind: 'call' | 'subscribe' | 'unsubscribe';
		what: 'logs' | 'members';
		id: number;
		subscription: number;
		method: string;
		args: unknown[];
		topicId: string;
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
			answer({ kind: 'result', id, error: String(error) });
		}
	}

	function onMessage(event: MessageEvent<ToolMessage>) {
		if (event.source !== frame?.contentWindow || event.data.toolApi !== true) {
			return;
		}
		const message = event.data;
		if (message.kind === 'call') answerCall(message);
		if (message.kind === 'subscribe') {
			const { subscription, topicId, what } = message;
			const update = (value: unknown) =>
				answer({ kind: 'update', subscription, value });
			const stop =
				what === 'members'
					? api.subscribeMembers(topicId, update)
					: api.subscribeLogs(topicId, update);
			stopUpdates.set(subscription, stop);
		}
		if (message.kind === 'unsubscribe') stopListening(message.subscription);
	}

	function stopListening(subscription: number) {
		stopUpdates.get(subscription)?.();
		stopUpdates.delete(subscription);
	}

	$effect(() => {
		window.addEventListener('message', onMessage);
		const stopEphemeral = api.onEphemeral(message =>
			answer({ kind: 'ephemeral', message }),
		);
		return () => {
			window.removeEventListener('message', onMessage);
			stopEphemeral();
			[...stopUpdates.keys()].forEach(stopListening);
		};
	});
</script>

<!-- No allow-same-origin: the tool must not reach the shell or its storage. -->
<iframe
	bind:this={frame}
	title="tool"
	data-testid="tool-frame"
	sandbox="allow-scripts allow-forms"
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
