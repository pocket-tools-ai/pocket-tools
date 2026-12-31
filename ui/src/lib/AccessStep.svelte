<script lang="ts">
	// A computer has no store: it uses the plan its person bought on their phone.
	import { Button, Preloader, f7 } from 'framework7-svelte';

	import { type Provider, signIn } from './account';
	import type { AccountAction } from './account-action.svelte';
	import type { MissingAccess } from './editor/access.svelte';
	import { m } from './paraglide/messages.js';
	import { buyPlan, handOverPlanFromStore, planPrice } from './plan';

	let {
		missing,
		accountAction,
		ondone = () => {},
	}: {
		missing: MissingAccess;
		/** Whoever shows this shows its failure too. */
		accountAction: AccountAction;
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
		if (missing === 'plan') planPrice().then(found => (price = found ?? null));
	});

	async function runAccountAction(
		doing: () => Promise<boolean | void>,
		failed: string,
		refused?: string,
	) {
		if (await accountAction.run(doing, failed, refused)) ondone();
	}
</script>

{#if missing === 'sign-in'}
	{#each providers as provider (provider)}
		<Button
			fill
			round
			large
			onClick={() =>
				runAccountAction(() => signIn(provider), m.plan_sign_in_failed())}
			disabled={accountAction.busy}
			data-testid="plan-sign-in-{provider}"
		>
			{SIGN_IN_WITH[provider]()}
		</Button>
	{/each}
{:else if price === undefined}
	<div class="text-align-center"><Preloader /></div>
{:else if price === null}
	<p>{m.plan_no_store()}</p>
{:else}
	<p>{m.plan_text({ price })}</p>
	<Button
		fill
		round
		large
		onClick={() => runAccountAction(buyPlan, m.plan_buy_failed())}
		disabled={accountAction.busy}
		data-testid="plan-subscribe"
	>
		{m.plan_subscribe()}
	</Button>
	<Button
		round
		large
		onClick={() =>
			runAccountAction(
				handOverPlanFromStore,
				m.plan_restore_failed(),
				m.plan_not_found(),
			)}
		disabled={accountAction.busy}
	>
		{m.plan_restore()}
	</Button>
{/if}
