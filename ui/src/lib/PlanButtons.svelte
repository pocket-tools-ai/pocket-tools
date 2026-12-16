<script lang="ts">
	// Getting the plan: in the phone's store, or, if it was bought already,
	// found there again. A computer has no store to buy it in: it uses the
	// plan of whoever signs in, bought on their phone.
	import { Button, Preloader } from 'framework7-svelte';

	import { m } from './paraglide/messages.js';
	import { planPrice } from './plan';

	let {
		disabled,
		onsubscribe,
		onrestore,
	}: {
		disabled: boolean;
		onsubscribe(): void;
		onrestore(): void;
	} = $props();

	/** `null` where there is no store to buy it in. */
	let price = $state<string | null>();
	planPrice().then(found => (price = found ?? null));
</script>

{#if price === undefined}
	<Preloader />
{:else if price === null}
	<p>{m.plan_no_store()}</p>
{:else}
	<p>{m.plan_text({ price })}</p>
	<Button
		fill
		round
		large
		onClick={onsubscribe}
		{disabled}
		data-testid="plan-subscribe"
	>
		{m.plan_subscribe()}
	</Button>
	<Button round large onClick={onrestore} {disabled}>
		{m.plan_restore()}
	</Button>
{/if}
