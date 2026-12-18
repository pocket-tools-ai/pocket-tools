<script lang="ts">
	import { QueryClientProvider } from '@tanstack/svelte-query';
	import { App, View } from 'framework7-svelte';

	import { listenToBackButton } from './lib/back-button';
	import { commands } from './lib/bindings';
	import { installSharedTools } from './lib/links';
	import { m } from './lib/paraglide/messages.js';
	import { openToolsFromNotifications } from './lib/notifications';
	import { queryClient } from './lib/queries/client';
	import { chosenTheme } from './lib/theme';
	import { routeOfThisWindow, toolOfThisWindow } from './lib/tool-window';
	import ToolRenderer from './lib/ToolRenderer.svelte';
	import routes from './routes';

	const THEME_COLOR = '#2f6f5e';

	const at = routeOfThisWindow
		? `?route=${encodeURIComponent(routeOfThisWindow)}`
		: '';
	const firstPage = toolOfThisWindow ? `/tool/${toolOfThisWindow}/${at}` : '/';

	const params = {
		name: m.app_name(),
		theme: chosenTheme(),
		darkMode: 'auto',
		colors: { primary: THEME_COLOR },
		routes,
		touch: { tapHold: true },
		dialog: { buttonOk: m.ok(), buttonCancel: m.cancel() },
	};

	// Framework7 must have set up its views before a link can navigate.
	$effect(() => {
		// Shared tools are offered once, in the launcher's window.
		if (toolOfThisWindow) return;
		installSharedTools().catch(error =>
			console.error('Could not follow shared links', error),
		);
	});

	$effect(listenToBackButton);

	$effect(() => {
		if (toolOfThisWindow) return;
		return openToolsFromNotifications();
	});

	// Change requests and their answers come in while a tool's network
	// runs: the app catches up when it starts and comes back to the
	// foreground.
	$effect(() => {
		if (toolOfThisWindow) return;
		const catchUp = () =>
			commands
				.catchUpOnChangeRequests()
				.catch(error => console.error('Could not catch up', error));
		const onVisible = () => {
			if (document.visibilityState === 'visible') catchUp();
		};
		catchUp();
		document.addEventListener('visibilitychange', onVisible);
		return () => document.removeEventListener('visibilitychange', onVisible);
	});
</script>

<!-- Around Framework7's app: what it routes to, pages and modals alike, is
     inside it. -->
<QueryClientProvider client={queryClient}>
	<App {...params}>
		<View main url={firstPage} mdSwipeBack />
	</App>
	{#if !toolOfThisWindow}
		<ToolRenderer />
	{/if}
</QueryClientProvider>
