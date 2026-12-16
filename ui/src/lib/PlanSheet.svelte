<script lang="ts">
	// What stands between someone and the tool editor's models, in the
	// moment: signing in, or then the plan that pays for them. The rest of
	// the account is on its own page.
	import {
		Block,
		BlockTitle,
		Button,
		Link,
		Sheet,
		f7,
	} from 'framework7-svelte';
	import { onMount } from 'svelte';

	import PlanButtons from './PlanButtons.svelte';
	import SignInButtons from './SignInButtons.svelte';
	import { signIn } from './account';
	import { Attempts, done } from './attempts.svelte';
	import { m } from './paraglide/messages.js';
	import { buyPlan, findPlan } from './plan';

	let {
		step,
		onclose,
	}: {
		/** What is missing: someone signed in, or their plan. */
		step: 'sign-in' | 'plan';
		/** `done` if it is no longer missing. */
		onclose(done: boolean): void;
	} = $props();

	const attempts = new Attempts();
	let opened = $state(false);
	let finished = false;

	// Opened once it is there, so that it slides in.
	onMount(() => {
		opened = true;
	});

	function close(done: boolean) {
		finished = done;
		opened = false;
	}

	async function attempt(doing: () => Promise<boolean>, failed: string) {
		if (await attempts.attempt(doing, failed)) close(true);
	}

	function seeAccount() {
		close(false);
		f7.views.main.router.navigate('/account/');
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
	data-busy={attempts.busy || undefined}
>
	<BlockTitle medium>{m.plan_title()}</BlockTitle>
	<Block>
		{#if step === 'sign-in'}
			<p>{m.plan_sign_in_text()}</p>
			<SignInButtons
				disabled={attempts.busy}
				onsignin={provider =>
					attempt(
						done(() => signIn(provider)),
						m.plan_sign_in_failed(),
					)}
			/>
		{:else}
			<PlanButtons
				disabled={attempts.busy}
				onsubscribe={() => attempt(done(buyPlan), m.plan_buy_failed())}
				onrestore={() => attempt(findPlan, m.plan_not_found())}
			/>
			<p class="account">
				<Link
					onClick={seeAccount}
					disabled={attempts.busy}
					data-testid="plan-see-account"
				>
					{m.plan_see_account()}
				</Link>
			</p>
		{/if}
		{#if attempts.told}<p>{attempts.told}</p>{/if}
		<Button round large onClick={() => close(false)} disabled={attempts.busy}>
			{m.plan_not_now()}
		</Button>
	</Block>
</Sheet>

<style>
	.account {
		display: flex;
		justify-content: center;
	}
</style>
