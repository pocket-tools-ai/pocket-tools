<script lang="ts">
	import { Page } from 'framework7-svelte';

	import ToolFrame from '../lib/ToolFrame.svelte';
	import { commands } from '../lib/bindings';
	import { ToolApi } from '../lib/tool-api';
	import { toolFileUrl } from '../lib/tool-files';
	import { rememberRoute } from '../lib/tool-routes';

	let {
		f7route,
	}: { f7route: { params: { toolId: string }; query: { route?: string } } } =
		$props();

	const toolId = $derived(f7route.params.toolId);
	const api = $derived(new ToolApi({ tool: toolId }));

	// The tool's network runs only while the tool is on screen, and opening
	// it moves the tool to its author's newest version first. A tool's own
	// window is destroyed without this page leaving, so the app closes its
	// network itself.
	let networkOpen = $state(false);
	$effect(() => {
		const opened = toolId;
		let left = false;
		const opening = commands
			.openTool(opened)
			.then(() => (networkOpen = !left))
			.catch(error => console.error(`Could not open ${opened}`, error));
		// Left before it opened: closed once it has, or the close would come
		// first and leave it open.
		return () => {
			left = true;
			networkOpen = false;
			void opening.finally(() => commands.closeTool(opened));
		};
	});
</script>

<Page name="tool" data-testid="tool-page" noNavbar noToolbar>
	<div class="full-screen">
		{#if networkOpen}
			<ToolFrame
				{api}
				src={toolFileUrl(toolId, 'index.html')}
				route={f7route.query.route}
				onRoute={route => rememberRoute(toolId, route)}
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
