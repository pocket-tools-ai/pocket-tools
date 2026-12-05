<script lang="ts">
	import { backend } from './context';

	let {
		toolId,
		preview = false,
		reloadCount = 0,
	}: { toolId: string; preview?: boolean; reloadCount?: number } = $props();

	let frame = $state<HTMLIFrameElement>();
	const stopLogs = new Map<number, () => void>();

	interface ToolMessage {
		toolApi?: true;
		kind: 'call' | 'subscribe' | 'unsubscribe';
		id: number;
		subscription: number;
		method: string;
		args: unknown[];
		ref: string;
	}

	function answer(message: object) {
		// A sandboxed frame has no origin of its own to name as the target.
		frame?.contentWindow?.postMessage(message, '*');
	}

	async function answerCall({ id, method, args }: ToolMessage) {
		try {
			const value = await backend.toolApi(toolId, preview).call(method, args);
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
			const { subscription, ref } = message;
			const stop = backend
				.toolApi(toolId, preview)
				.subscribeLogs(ref, logs =>
					answer({ kind: 'logs', subscription, logs }),
				);
			stopLogs.set(subscription, stop);
		}
		if (message.kind === 'unsubscribe') stopListening(message.subscription);
	}

	function stopListening(subscription: number) {
		stopLogs.get(subscription)?.();
		stopLogs.delete(subscription);
	}

	$effect(() => {
		window.addEventListener('message', onMessage);
		return () => {
			window.removeEventListener('message', onMessage);
			[...stopLogs.keys()].forEach(stopListening);
		};
	});
</script>

{#key reloadCount}
	<!-- No allow-same-origin: the tool must not reach the shell or its storage. -->
	<iframe
		bind:this={frame}
		title="tool"
		data-testid="tool-frame"
		sandbox="allow-scripts allow-forms"
		src={backend.toolUrl(toolId, 'index.html')}
	></iframe>
{/key}

<style>
	iframe {
		width: 100%;
		height: 100%;
		border: 0;
		display: block;
		background: Canvas;
	}
</style>
