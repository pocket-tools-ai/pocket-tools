<script lang="ts">
	import { listen } from '@tauri-apps/api/event';
	import { Page, f7 } from 'framework7-svelte';

	import ToolFrame from '../lib/ToolFrame.svelte';
	import { backend } from '../lib/backend';
	import { m } from '../lib/paraglide/messages.js';

	let { f7route }: { f7route: { params: { toolId: string } } } = $props();

	const toolId = $derived(f7route.params.toolId);

	// The tool's network runs only while the tool is on screen. A tool's own
	// window is destroyed without this page leaving, so the app closes its
	// network itself.
	let networkOpen = $state(false);
	$effect(() => {
		const opened = toolId;
		backend
			.openTool(opened)
			.then(() => (networkOpen = true))
			.catch(error => console.error(`Could not open ${opened}`, error));
		return () => {
			networkOpen = false;
			backend.closeTool(opened);
		};
	});

	// A newer version of the tool arrived while it is open: it takes it when
	// closed and opened again, which the person can do right here.
	$effect(() => {
		const opened = toolId;
		const stopListening = listen<string>('tool-update-ready', ({ payload }) => {
			if (payload !== opened) return;
			f7.dialog.confirm(m.tool_update_ready(), m.tool_update_title(), () =>
				reload(opened),
			);
		});
		return () => {
			stopListening.then(stop => stop());
		};
	});

	async function reload(opened: string) {
		networkOpen = false;
		await backend.closeTool(opened);
		if (opened !== toolId) return;
		await backend.openTool(opened);
		networkOpen = true;
	}
</script>

<Page name="tool" data-testid="tool-page" noNavbar noToolbar>
	<div class="full-screen">
		{#if networkOpen}
			<ToolFrame
				api={backend.toolApi(toolId)}
				src={backend.toolUrl(toolId, 'index.html')}
			/>
		{/if}
	</div>
	<!-- The tool fills the screen and swallows every touch, so the app keeps
	     this strip for itself: a swipe that starts on it goes back. -->
	<div class="back-edge" data-testid="tool-back-edge"></div>
</Page>

<style>
	.full-screen {
		height: 100%;
	}

	/* Inside the 30px from the edge where Framework7 starts a swipe back. */
	.back-edge {
		position: absolute;
		inset-block: 0;
		inset-inline-start: 0;
		width: 20px;
		z-index: 10;
	}
</style>
