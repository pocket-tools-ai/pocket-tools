<script lang="ts">
	// Signing in, or getting the plan: in the phone's store, or, if it was
	// bought already, found there again. A computer has no store to buy it in:
	// it uses the plan of whoever signs in, bought on their phone.
	import { Button, Preloader, f7 } from 'framework7-svelte';

	import { type Provider, signIn } from './account';
	import { type Attempts, done } from './attempts.svelte';
	import type { Missing } from './editor/access.svelte';
	import { m } from './paraglide/messages.js';
	import { buyPlan, findPlan, planPrice } from './plan';

	let {
		step,
		attempts,
		ondone = () => {},
	}: {
		step: Missing;
		/** Shared with whoever shows this, which says why the last one failed. */
		attempts: Attempts;
		/** It is no longer missing. */
		ondone?(): void;
	} = $props();

	// Apple asks an iPhone app that signs in with Google to offer its own.
	const providers: Provider[] = f7.device.ios
		? ['apple', 'google']
		: ['google'];
	const SIGN_IN_WITH: Record<Provider, () => string> = {
		apple: m.plan_sign_in_apple,
		google: m.plan_sign_in_google,
	};

	/** `null` where there is no store to buy it in. */
	let price = $state<string | null>();
	$effect(() => {
		if (step === 'plan') planPrice().then(found => (price = found ?? null));
	});

	async function attempt(doing: () => Promise<boolean>, failed: string) {
		if (await attempts.attempt(doing, failed)) ondone();
	}
</script>

{#if step === 'sign-in'}
	{#each providers as provider (provider)}
		<Button
			fill
			round
			large
			onClick={() =>
				attempt(
					done(() => signIn(provider)),
					m.plan_sign_in_failed(),
				)}
			disabled={attempts.busy}
			data-testid="plan-sign-in-{provider}"
		>
			{SIGN_IN_WITH[provider]()}
		</Button>
	{/each}
{:else if price === undefined}
	<Preloader />
{:else if price === null}
	<p>{m.plan_no_store()}</p>
{:else}
	<p>{m.plan_text({ price })}</p>
	<Button
		fill
		round
		large
		onClick={() => attempt(done(buyPlan), m.plan_buy_failed())}
		disabled={attempts.busy}
		data-testid="plan-subscribe"
	>
		{m.plan_subscribe()}
	</Button>
	<Button
		round
		large
		onClick={() => attempt(findPlan, m.plan_not_found())}
		disabled={attempts.busy}
	>
		{m.plan_restore()}
	</Button>
{/if}
