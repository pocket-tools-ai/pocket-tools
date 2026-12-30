<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
	import { Page } from 'framework7-svelte';
	import { untrack } from 'svelte';

	import FixItBar from '../lib/FixItBar.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import { commands, events } from '../lib/bindings';
	import { bridgedCallDialogs } from '../lib/bridged-call-dialogs';
	import { ToolMicrophone, toolsCanHaveMicrophone } from '../lib/microphone';
	import { type PageError, withPageErrorAdded } from '../lib/page-errors';
	import { toolQueries } from '../lib/queries/tools';
	import { httpRequestDialogs } from '../lib/http-request-dialogs';
	import { ToolApi } from '../lib/tool-api';
	import { toolFileUrl } from '../lib/tool-files';
	import { shareInTool } from '../lib/tool-actions';
	import { rememberRoute } from '../lib/tool-routes';
	import { showCustomizationMerge } from '../lib/show-tool';
	import { toolOfThisWindow } from '../lib/tool-window';

	let {
		f7route,
	}: { f7route: { params: { toolId: string }; query: { route?: string } } } =
		$props();

	const toolId = $derived(f7route.params.toolId);
	const { api, microphone, close } = $derived.by(() => {
		const closing = new AbortController();
		const page = { isOutOfSight, unloadTool };
		return {
			api: new ToolApi(
				{ tool: toolId },
				bridgedCallDialogs,
				closing.signal,
				httpRequestDialogs(toolId),
			),
			microphone: new ToolMicrophone(toolId, page, closing.signal),
			close: () => closing.abort(),
		};
	});
	$effect(() => close);
	let isUnloaded = $state(false);
	// Another page may be on top of this one, or about to be.
	let hasLeftPage = false;
	function unloadTool() {
		errorsSinceLoaded = [];
		isUnloaded = true;
	}
	function enterPage() {
		isUnloaded = false;
		hasLeftPage = false;
	}

	// Opening the network moves the tool to its author's newest version. The tool
	// loads meanwhile, and its calls wait. A tool's own window is destroyed
	// without this page leaving, so the app closes its network itself.
	let networkOpen = $state<Promise<unknown>>(new Promise(() => {}));
	// Then every call fails, which nothing in the tool can fix.
	let hasNetworkFailed = $state(false);
	function openNetwork() {
		const before = installed.data?.find(({ id }) => id === toolId);
		const opening = commands.openTool(toolId);
		networkOpen = opening;
		opening.then(
			() => {
				hasNetworkFailed = false;
				// Only when this open made it diverge: one that did before, or may
				// have, opens from its badge.
				if (before && before.customization !== 'diverged') mergeIfDiverged();
			},
			error => {
				hasNetworkFailed = true;
				console.error(`Could not open ${toolId}`, error);
			},
		);
	}
	$effect(() => {
		const opened = toolId;
		untrack(openNetwork);
		// Closed only once it has opened, or the close could come first.
		return () => {
			void networkOpen
				.catch(() => {})
				.finally(() => commands.closeTool(opened));
		};
	});

	// Moving to the newest version may have made the customization diverge just
	// now. One that diverged before opens here only when the person chose so.
	// A tool's own window leaves the editor to the app's. By the time it is
	// known the person may have left, and the editor would take the place of
	// whatever shows now.
	$effect(() => () => (hasLeftPage = true));
	async function mergeIfDiverged() {
		if (toolOfThisWindow) return;
		const about = await commands.tool(toolId).catch(error => {
			console.warn(`Could not read ${toolId}`, error);
			return undefined;
		});
		if (hasLeftPage || about?.customization !== 'diverged') return;
		showCustomizationMerge(toolId, {
			route: currentRoute,
			replacing: 'toolPage',
		});
	}

	const installed = createQuery(() => toolQueries.installed());
	const runningBundle = $derived(
		installed.data?.find(({ id }) => id === toolId)?.runningBundle,
	);
	let shownBundle: string | undefined;
	let reloads = $state(0);
	let errorsSinceLoaded = $state<PageError[]>([]);
	// A tool loaded again opens here, and a notification of this place doesn't
	// show.
	let currentRoute = $state(untrack(() => f7route.query.route));
	// Opening the tool, or saving a change to it, may move it to a newer version.
	$effect(() => {
		const running = runningBundle;
		if (!running || running === shownBundle) return;
		const isFirst = shownBundle === undefined;
		shownBundle = running;
		if (!isFirst) untrack(reloadOnNewVersion);
	});
	function reloadOnNewVersion() {
		errorsSinceLoaded = [];
		openNetwork();
		reloads += 1;
	}

	let shown = $state<HTMLElement>();

	// Another page of the same tool may be under this one.
	function onScreen() {
		return (
			document.visibilityState === 'visible' &&
			shown?.closest('.page-current') != null
		);
	}

	// One still coming in is not yet the router's current page.
	function isOutOfSight() {
		return (
			document.visibilityState !== 'visible' ||
			shown?.closest('.page-previous') != null
		);
	}

	// With no answer in time, the notification shows.
	$effect(() => {
		const listening = events
			.routeOnScreenRequested(getCurrentWebviewWindow())
			.listen(({ payload: { requestId, toolId: of } }) => {
				if (of !== toolId || !onScreen()) return;
				commands
					.answerRouteOnScreen(requestId, currentRoute ?? '/')
					.catch(() => {});
			});
		return () => {
			listening.then(stop => stop()).catch(() => {});
		};
	});
</script>

<Page
	name="tool"
	data-testid="tool-page"
	noNavbar
	noToolbar
	onPageBeforeIn={enterPage}
	onPageAfterIn={enterPage}
	onPageBeforeOut={() => (hasLeftPage = true)}
>
	<div class="full-screen" bind:this={shown}>
		{#key reloads}
			{#if !isUnloaded}
				<ToolFrame
					{api}
					ready={networkOpen}
					src={toolFileUrl(toolId, 'index.html')}
					route={currentRoute}
					askForMicrophone={toolsCanHaveMicrophone
						? microphone.letToolRequestIt
						: undefined}
					onRoute={route => {
						currentRoute = route;
						rememberRoute(toolId, route);
					}}
					onShare={async ({ route, title }) => {
						const tool = installed.data?.find(({ id }) => id === toolId);
						if (!tool) throw new Error('the tool is not installed');
						await shareInTool(tool, route ?? currentRoute ?? null, title);
					}}
					onPageError={error =>
						(errorsSinceLoaded = withPageErrorAdded(errorsSinceLoaded, error))}
				/>
			{/if}
		{/key}
	</div>
	{#key reloads}
		<FixItBar
			{toolId}
			errors={hasNetworkFailed ? [] : errorsSinceLoaded}
			onAskedToFix={() => (errorsSinceLoaded = [])}
		/>
	{/key}
	<!-- The tool swallows every touch: a swipe back starts on this strip. -->
	<div class="back-edge" data-testid="tool-back-edge"></div>
</Page>

<style>
	/* The keyboard covers the page, and a tool can't tell how much of it. */
	.full-screen {
		height: 100%;
		box-sizing: border-box;
		padding-bottom: var(--keyboard-inset-height, 0px);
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
