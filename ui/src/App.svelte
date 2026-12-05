<script lang="ts">
	import { App, View } from 'framework7-svelte';

	import { backend } from './lib/context';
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
	const firstUrl = backend.profile.value === undefined ? '/profile/' : '/';
</script>

<App {...params}>
	<View main url={firstUrl} />
</App>
