<script lang="ts">
	import { App, View } from 'framework7-svelte';

	import { installSharedTools } from './lib/links';
	import { m } from './lib/paraglide/messages.js';
	import routes from './routes';

	const THEME_COLOR = '#2f6f5e';

	const params = {
		name: m.app_name(),
		theme: 'auto',
		darkMode: 'auto',
		colors: { primary: THEME_COLOR },
		routes,
		touch: { tapHold: true },
	};

	// Framework7 must have set up its views before a link can navigate.
	$effect(() => {
		installSharedTools().catch(error =>
			console.error('Could not follow shared links', error),
		);
	});
</script>

<App {...params}>
	<View main url="/" mdSwipeBack />
</App>
