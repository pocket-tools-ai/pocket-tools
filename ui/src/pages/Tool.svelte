<script lang="ts">
	import { Page } from 'framework7-svelte';

	import ToolFrame from '../lib/ToolFrame.svelte';
	import { backend } from '../lib/backend';

	let {
		f7router,
		f7route,
	}: {
		f7router: { back: () => void };
		f7route: { params: { toolId: string } };
	} = $props();

	const toolId = $derived(f7route.params.toolId);

	// The tool's network runs only while the tool is on screen.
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

	// Where there is no edge to swipe from. It only hears the key while the
	// tool's frame does not have the keyboard.
	function leaveOnEscape(event: KeyboardEvent) {
		if (event.key === 'Escape') f7router.back();
	}
</script>

<svelte:window onkeydown={leaveOnEscape} />

<Page name="tool" data-testid="tool-page" noNavbar noToolbar>
	<div class="full-screen">
		{#if networkOpen}
			<ToolFrame {toolId} />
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
