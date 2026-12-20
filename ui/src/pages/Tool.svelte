<script lang="ts">
	import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
	import { Page } from 'framework7-svelte';

	import ToolFrame from '../lib/ToolFrame.svelte';
	import { commands, events } from '../lib/bindings';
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

	// Where in the tool the person is, as the tool last said: a notification
	// of the place on screen doesn't show, one of anywhere else does.
	let saidRoute = $state<string>();
	const routeOnScreen = $derived(saidRoute ?? f7route.query.route ?? '/');

	let shown = $state<HTMLElement>();

	// The page the router shows, one the person can see: another page of the
	// same tool may be under it, at another place.
	function onScreen() {
		return (
			document.visibilityState === 'visible' &&
			shown?.closest('.page-current') != null
		);
	}

	// Only the page on screen answers: one that doesn't answer in time is
	// not where the person is, and a notification then shows.
	$effect(() => {
		const listening = events
			.whereInToolAsked(getCurrentWebviewWindow())
			.listen(({ payload: { asked, toolId: of } }) => {
				if (of !== toolId || !onScreen()) return;
				commands.hereInTool(asked, routeOnScreen).catch(() => {});
			});
		return () => {
			listening.then(stop => stop()).catch(() => {});
		};
	});
</script>

<Page name="tool" data-testid="tool-page" noNavbar noToolbar>
	<div class="full-screen" bind:this={shown}>
		{#if networkOpen}
			<ToolFrame
				{api}
				src={toolFileUrl(toolId, 'index.html')}
				route={f7route.query.route}
				onRoute={route => {
					saidRoute = route;
					rememberRoute(toolId, route);
				}}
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
