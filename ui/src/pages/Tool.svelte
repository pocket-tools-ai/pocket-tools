<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
	import { Page } from 'framework7-svelte';
	import { untrack } from 'svelte';

	import FixItBar from '../lib/FixItBar.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import { commands, events } from '../lib/bindings';
	import {
		dismissQuestions,
		bridgedCallDialogs,
	} from '../lib/bridged-call-dialogs';
	import { ToolMicrophone, toolsCanHaveMicrophone } from '../lib/microphone';
	import { type PageError, withPageErrorAdded } from '../lib/page-errors';
	import { toolQueries } from '../lib/queries/tools';
	import { ToolApi } from '../lib/tool-api';
	import { toolFileUrl } from '../lib/tool-files';
	import { rememberRoute } from '../lib/tool-routes';

	let {
		f7route,
	}: { f7route: { params: { toolId: string }; query: { route?: string } } } =
		$props();

	const toolId = $derived(f7route.params.toolId);
	const api = $derived(new ToolApi({ tool: toolId }, bridgedCallDialogs));
	const microphone = $derived(
		new ToolMicrophone(toolId, { isOutOfSight, unloadTool }),
	);
	let isUnloaded = $state(false);
	function unloadTool() {
		routeToOpenAt = saidRoute ?? routeToOpenAt;
		errorsSinceLoaded = [];
		isUnloaded = true;
	}
	const loadTool = () => (isUnloaded = false);

	// The tool's network runs only while the tool is on screen, and opening
	// it moves the tool to its author's newest version first. The tool loads
	// meanwhile, and can show its own loading screen: its calls wait for the
	// network, and fail if it never opens. A tool's own window is destroyed
	// without this page leaving, so the app closes its network itself.
	let networkOpen = $state<Promise<unknown>>(new Promise(() => {}));
	// Then every call fails, which nothing in the tool can fix.
	let hasNetworkFailed = $state(false);
	function openNetwork() {
		const opening = commands.openTool(toolId);
		networkOpen = opening;
		opening.then(
			() => (hasNetworkFailed = false),
			error => {
				hasNetworkFailed = true;
				console.error(`Could not open ${toolId}`, error);
			},
		);
	}
	$effect(() => {
		const opened = toolId;
		untrack(openNetwork);
		// Left before it opened: closed once it has, or the close would come
		// first and leave it open.
		return () => {
			void networkOpen
				.catch(() => {})
				.finally(() => commands.closeTool(opened));
		};
	});

	const installed = createQuery(() => toolQueries.installed());
	const runningBundle = $derived(
		installed.data?.find(({ id }) => id === toolId)?.bundle,
	);
	let shownBundle: string | undefined;
	let reloads = $state(0);
	let errorsSinceLoaded = $state<PageError[]>([]);
	// Shown again, it opens where the person was.
	let routeToOpenAt = $state(untrack(() => f7route.query.route));
	// RequestInfo the tool may move it to its author's newest version, and so does
	// saving a change to it, whose network then runs on the one before.
	$effect(() => {
		const running = runningBundle;
		if (!running || running === shownBundle) return;
		const isFirst = shownBundle === undefined;
		shownBundle = running;
		if (!isFirst) untrack(reloadOnNewVersion);
	});
	function reloadOnNewVersion() {
		errorsSinceLoaded = [];
		routeToOpenAt = saidRoute ?? routeToOpenAt;
		openNetwork();
		reloads += 1;
	}

	// Where in the tool the person is, as the tool last said: a notification
	// of the place on screen doesn't show, one of anywhere else does.
	let saidRoute = $state<string>();
	const routeOnScreen = $derived(saidRoute ?? f7route.query.route ?? '/');

	$effect(() => {
		const onScreen = api;
		const itsMicrophone = microphone;
		return () => {
			onScreen.leave();
			itsMicrophone.leave();
			dismissQuestions();
		};
	});

	let shown = $state<HTMLElement>();

	// The page the router shows, one the person can see: another page of the
	// same tool may be under it, at another place.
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

	// Only the page on screen answers: one that doesn't answer in time is
	// not where the person is, and a notification then shows.
	$effect(() => {
		const listening = events
			.routeOnScreenRequested(getCurrentWebviewWindow())
			.listen(({ payload: { requestId, toolId: of } }) => {
				if (of !== toolId || !onScreen()) return;
				commands.answerRouteOnScreen(requestId, routeOnScreen).catch(() => {});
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
	onPageBeforeIn={loadTool}
	onPageAfterIn={loadTool}
>
	<div class="full-screen" bind:this={shown}>
		{#key reloads}
			{#if !isUnloaded}
				<ToolFrame
					{api}
					ready={networkOpen}
					src={toolFileUrl(toolId, 'index.html')}
					route={routeToOpenAt}
					askForMicrophone={toolsCanHaveMicrophone
						? microphone.letToolRequestIt
						: undefined}
					onRoute={route => {
						saidRoute = route;
						rememberRoute(toolId, route);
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
