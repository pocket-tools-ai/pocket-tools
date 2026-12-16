<script lang="ts">
	import { Button, f7 } from 'framework7-svelte';

	import type { Provider } from './account';
	import { m } from './paraglide/messages.js';

	let {
		disabled,
		onsignin,
	}: { disabled: boolean; onsignin(provider: Provider): void } = $props();

	// Apple asks an iPhone app that signs in with Google to offer its own.
	const providers: Provider[] = f7.device.ios
		? ['apple', 'google']
		: ['google'];
	const SIGN_IN_WITH: Record<Provider, () => string> = {
		apple: m.plan_sign_in_apple,
		google: m.plan_sign_in_google,
	};
</script>

{#each providers as provider (provider)}
	<Button
		fill
		round
		large
		onClick={() => onsignin(provider)}
		{disabled}
		data-testid="plan-sign-in-{provider}"
	>
		{SIGN_IN_WITH[provider]()}
	</Button>
{/each}
