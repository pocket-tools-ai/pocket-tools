<script lang="ts">
	// What stands between someone and the tool editor's models: signing in,
	// and then the plan that pays for them. A computer has no store to buy
	// it in: it uses the plan of whoever signs in, bought on their phone.
	import {
		Block,
		BlockTitle,
		Button,
		Preloader,
		Sheet,
	} from 'framework7-svelte';
	import { onMount } from 'svelte';

	import { signIn } from './account';
	import { m } from './paraglide/messages.js';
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

	/** `null` where there is no store to buy it in. */
	let price = $state<string | null>();
	let busy = $state(false);
	let told = $state('');
	let opened = $state(false);
	let finished = false;

	planPrice().then(found => (price = found ?? null));
	// Opened once it is there, so that it slides in.
	onMount(() => {
		opened = true;
	});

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
</script>

<!-- Closed by its buttons alone, so that nobody leaves halfway through
     signing in or buying. -->
<Sheet
	{opened}
	backdrop
	closeByBackdropClick={false}
	style="height: auto"
	onSheetClosed={() => onclose(finished)}
	data-testid="plan-sheet"
>
	<BlockTitle medium>{m.plan_title()}</BlockTitle>
	<Block>
		{#if step === 'sign-in'}
			<p>{m.plan_sign_in_text()}</p>
			<Button
				fill
				round
				large
				onClick={() => attempt(done(signIn), m.plan_sign_in_failed())}
				disabled={busy}
				data-testid="plan-sign-in"
			>
				{m.plan_sign_in_google()}
			</Button>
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
		{#if told}<p>{told}</p>{/if}
		<Button round large onClick={() => close(false)} disabled={busy}>
			{m.plan_not_now()}
		</Button>
	</Block>
</Sheet>
