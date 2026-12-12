<script lang="ts">
	import { App, View } from 'framework7-svelte';

	import { installSharedTools } from './lib/links';
	import { m } from './lib/paraglide/messages.js';
	import { chosenTheme } from './lib/theme';
	import routes from './routes';

	const THEME_COLOR = '#2f6f5e';

	// A tool's own window, on a desktop, is this app opened on that tool.
	const toolOfThisWindow = new URLSearchParams(location.search).get('tool');
	const firstPage = toolOfThisWindow ? `/tool/${toolOfThisWindow}/` : '/';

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
</script>

<App {...params}>
	<View main url={firstPage} mdSwipeBack />
</App>
