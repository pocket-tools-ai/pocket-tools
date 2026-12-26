<script lang="ts">
	import { QueryClientProvider } from '@tanstack/svelte-query';
	import { App, View, f7, f7ready } from 'framework7-svelte';

	import { listenToBackButton } from './lib/back-button';
	import { commands } from './lib/bindings';
	import { offerToReportLastCrash } from './lib/error-reports';
	import { handleOpenRequests } from './lib/links';
	import { m } from './lib/paraglide/messages.js';
	import { queryClient } from './lib/queries/client';
	import {
		identityQueries,
		untilIdentityIsFilledIn,
	} from './lib/queries/identity';
	import { chosenTheme } from './lib/theme';
	import { routeOfThisWindow, toolOfThisWindow } from './lib/tool-window';
	import AttemptRenderer from './lib/AttemptRenderer.svelte';
	import routes from './routes';

	const THEME_COLOR = '#1f2869';

	const at = routeOfThisWindow
		? `?route=${encodeURIComponent(routeOfThisWindow)}`
		: '';
	const identityName = queryClient.getQueryData(
		identityQueries.name().queryKey,
	);
	const asksIdentityFirst = !toolOfThisWindow && identityName === '';
	const firstPage = asksIdentityFirst
		? '/identity/'
		: toolOfThisWindow
			? `/tool/${toolOfThisWindow}/${at}`
			: '/';

	const params = {
		name: m.app_name(),
		theme: chosenTheme(),
		darkMode: 'auto',
		colors: { primary: THEME_COLOR },
		routes,
		navbar: { snapPageScrollToTransparentNavbar: false },
		touch: { tapHold: true },
		dialog: { buttonOk: m.ok(), buttonCancel: m.cancel() },
	};

	const replaceIdentityWithLauncher = () =>
		new Promise<void>(resolve =>
			f7ready(() => {
				const { router } = f7.views.main;
				router.once('routeChanged', () => resolve());
				router.navigate('/', { clearPreviousHistory: true });
			}),
		);

	// In an effect: nothing can navigate before Framework7 has set up its views.
	$effect(() => {
		if (toolOfThisWindow) return;
		untilIdentityIsFilledIn()
			.then(async () => {
				if (asksIdentityFirst) await replaceIdentityWithLauncher();
				await handleOpenRequests();
			})
			.catch(error =>
				console.error('Could not follow what opens the app', error),
			);
	});

	$effect(() => {
		if (toolOfThisWindow) return;
		offerToReportLastCrash().catch(error =>
			console.error('Could not tell whether the app broke', error),
		);
	});

	$effect(listenToBackButton);

	// Change requests and their answers come in only while a tool's network
	// runs, so the app looks for them as it starts and comes back to the front.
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

<QueryClientProvider client={queryClient}>
	<App {...params}>
		<View main url={firstPage} mdSwipeBack />
	</App>
	{#if !toolOfThisWindow}
		<AttemptRenderer />
	{/if}
</QueryClientProvider>
