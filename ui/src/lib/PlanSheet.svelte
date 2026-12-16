<script lang="ts">
	// What stands between someone and the tool editor's models: signing in,
	// and then the plan that pays for them. A computer has no store to buy
	// it in: it uses the plan of whoever signs in, bought on their phone.
	import {
		Block,
		BlockTitle,
		Button,
		Link,
		Preloader,
		Sheet,
		f7,
	} from 'framework7-svelte';
	import { createQuery } from '@tanstack/svelte-query';
	import { onMount, untrack } from 'svelte';

	import { type Provider, forgetSession, signIn } from './account';
	import { gatewayQueries } from './queries/gateway';

	import { m } from './paraglide/messages.js';
	import { getLocale } from './paraglide/runtime.js';
	import { buyPlan, findPlan, planPrice } from './plan';

	let {
		step,
		onclose,
	}: {
		/** What is missing: someone signed in, or their plan. */
		step: 'sign-in' | 'plan';
		/** `done` if it is no longer missing. */
		onclose(done: boolean): void;
	} = $props();

	// Signing out of the plan's step leaves signing in missing.
	let missing = $state(untrack(() => step));
	/** `null` where there is no store to buy it in. */
	let price = $state<string | null>();
	// A plan bought on another device shows here what it has left; once
	// signed out, what it had left is no longer shown.
	const credits = createQuery(() => gatewayQueries.credits());
	const left = $derived(credits.isSuccess ? credits.data : undefined);
	let busy = $state(false);
	let told = $state('');
	let opened = $state(false);
	let finished = false;

	// Apple asks an iPhone app that signs in with Google to offer its own.
	const providers: Provider[] = f7.device.ios
		? ['apple', 'google']
		: ['google'];
	const SIGN_IN_WITH: Record<Provider, () => string> = {
		apple: m.plan_sign_in_apple,
		google: m.plan_sign_in_google,
	};

	planPrice().then(found => (price = found ?? null));
	// Opened once it is there, so that it slides in.
	onMount(() => {
		opened = true;
	});

	const day = (millis: number) =>
		new Date(millis).toLocaleDateString(getLocale());

	function close(done: boolean) {
		finished = done;
		opened = false;
	}

	/** Does it; closes the sheet if that went well, says why if not. */
	async function attempt(doing: () => Promise<boolean>, failed: string) {
		busy = true;
		told = '';
		try {
			if (await doing()) close(true);
			else told = failed;
		} catch (error) {
			told = `${failed} (${String(error)})`;
		} finally {
			busy = false;
		}
	}

	const done = (doing: () => Promise<void>) => () => doing().then(() => true);

	async function signOut() {
		await forgetSession();
		told = '';
		missing = 'sign-in';
	}
</script>

<!-- Closed by its buttons, or by back while nothing is under way: back
     leaves a sheet marked busy alone, so that nobody leaves halfway through
     signing in or buying. -->
<Sheet
	{opened}
	backdrop
	closeByBackdropClick={false}
	style="height: auto"
	onSheetClosed={() => onclose(finished)}
	data-testid="plan-sheet"
	data-busy={busy || undefined}
>
	<BlockTitle medium>{m.plan_title()}</BlockTitle>
	<Block>
		{#if missing === 'sign-in'}
			<p>{m.plan_sign_in_text()}</p>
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
					disabled={busy}
					data-testid="plan-sign-in-{provider}"
				>
					{SIGN_IN_WITH[provider]()}
				</Button>
			{/each}
		{:else}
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
					onClick={() => attempt(done(buyPlan), m.plan_buy_failed())}
					disabled={busy}
					data-testid="plan-subscribe"
				>
					{m.plan_subscribe()}
				</Button>
				<Button
					round
					large
					onClick={() => attempt(findPlan, m.plan_not_found())}
					disabled={busy}
				>
					{m.plan_restore()}
				</Button>
			{/if}
			{#if left?.renews}
				<p data-testid="plan-credits">
					{m.plan_credits_left({ left: left.left })}
					{m.plan_renews({ renews: day(left.renews) })}
				</p>
			{/if}
			<p class="account" data-testid="plan-account">
				<span>{m.plan_signed_in()}</span>
				<Link onClick={signOut} disabled={busy} data-testid="plan-sign-out">
					{m.plan_sign_out()}
				</Link>
			</p>
		{/if}
		{#if told}<p>{told}</p>{/if}
		<Button round large onClick={() => close(false)} disabled={busy}>
			{m.plan_not_now()}
		</Button>
	</Block>
</Sheet>

<style>
	.account {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: 12px;
	}
</style>
