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

	import AccessStep from './AccessStep.svelte';
	import { AccountAction } from './account-action.svelte';
	import type { MissingAccess } from './editor/access.svelte';
	import { m } from './paraglide/messages.js';

	let {
		missing,
		onclose,
	}: {
		missing: MissingAccess;
		/** `done` if it is no longer missing. */
		onclose(done: boolean): void;
	} = $props();

	const accountAction = new AccountAction();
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
	data-busy={accountAction.busy || undefined}
>
	<BlockTitle medium>{m.plan_title()}</BlockTitle>
	<Block>
		{#if missing === 'sign-in'}<p>{m.plan_sign_in_text()}</p>{/if}
		<AccessStep {missing} {accountAction} ondone={() => close(true)} />
		{#if missing === 'plan'}
			<p class="account">
				<Link
					onClick={seeAccount}
					disabled={accountAction.busy}
					data-testid="plan-see-account"
				>
					{m.plan_see_account()}
				</Link>
			</p>
		{/if}
		{#if accountAction.failure}<p>{accountAction.failure}</p>{/if}
		<Button
			round
			large
			onClick={() => close(false)}
			disabled={accountAction.busy}
		>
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
