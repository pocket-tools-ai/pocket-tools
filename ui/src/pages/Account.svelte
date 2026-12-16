<script lang="ts">
	// Who is signed in at the agent gateway, and what their plan has left:
	// the gateway says, and refuses whoever is not signed in. It keeps no
	// email or name, so nobody is shown by one.
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Block,
		BlockFooter,
		Button,
		Link,
		List,
		ListItem,
		Navbar,
		Page,
		Preloader,
	} from 'framework7-svelte';

	import PlanButtons from '../lib/PlanButtons.svelte';
	import SignInButtons from '../lib/SignInButtons.svelte';
	import { forgetSession, signIn } from '../lib/account';
	import { Attempts, done } from '../lib/attempts.svelte';
	import { isCommandError, messageOf } from '../lib/errors';
	import { m } from '../lib/paraglide/messages.js';
	import { getLocale } from '../lib/paraglide/runtime.js';
	import { buyPlan, findPlan } from '../lib/plan';
	import { gatewayQueries } from '../lib/queries/gateway';

	const credits = createQuery(() => gatewayQueries.credits());
	const attempts = new Attempts();

	const refusal = $derived(
		isCommandError(credits.error) ? credits.error.kind : undefined,
	);

	const day = (millis: number) =>
		new Date(millis).toLocaleDateString(getLocale());
</script>

<Page name="account" data-testid="account-page">
	<Navbar title={m.account_title()} backLink />

	{#if credits.isPending}
		<Block class="text-align-center"><Preloader /></Block>
	{:else if refusal === 'signedOut'}
		<Block data-testid="account-signed-out">
			<p>{m.account_signed_out()}</p>
			<SignInButtons
				disabled={attempts.busy}
				onsignin={provider =>
					attempts.attempt(
						done(() => signIn(provider)),
						m.plan_sign_in_failed(),
					)}
			/>
		</Block>
	{:else if refusal === 'noGateway'}
		<Block data-testid="account-no-gateway">
			<p>{m.account_no_gateway()}</p>
		</Block>
	{:else if credits.isError}
		<Block data-testid="account-failed">
			<p>{m.account_failed({ why: messageOf(credits.error) })}</p>
			<Button round large onClick={() => credits.refetch()}>
				{m.account_try_again()}
			</Button>
		</Block>
	{:else if credits.data}
		<List insetIos strongIos dividersIos>
			<ListItem title={m.plan_signed_in()} data-testid="account-signed-in">
				{#snippet after()}
					<Link
						onClick={() =>
							attempts.attempt(done(forgetSession), m.account_try_again())}
						disabled={attempts.busy}
						data-testid="account-sign-out"
					>
						{m.plan_sign_out()}
					</Link>
				{/snippet}
			</ListItem>
		</List>
		{#if credits.data.renews}
			<List insetIos strongIos dividersIos>
				<ListItem
					title={m.plan_credits_left({ left: credits.data.left })}
					footer={m.plan_renews({ renews: day(credits.data.renews) })}
					data-testid="account-credits"
				/>
			</List>
		{:else}
			<BlockFooter>{m.account_no_plan()}</BlockFooter>
			<Block data-testid="account-no-plan">
				<PlanButtons
					disabled={attempts.busy}
					onsubscribe={() =>
						attempts.attempt(done(buyPlan), m.plan_buy_failed())}
					onrestore={() => attempts.attempt(findPlan, m.plan_not_found())}
				/>
			</Block>
		{/if}
	{/if}
	{#if attempts.told}<Block><p>{attempts.told}</p></Block>{/if}
</Page>
