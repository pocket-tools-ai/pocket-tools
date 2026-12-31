<script lang="ts">
	// What the person's plan at the agent gateway has left: the gateway says,
	// and refuses whoever is not signed in. It keeps no email or name, and is
	// told none.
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
		theme,
	} from 'framework7-svelte';

	import AccessStep from '../lib/AccessStep.svelte';
	import PageLoading from '../lib/PageLoading.svelte';
	import { AccountAction } from '../lib/account-action.svelte';
	import { messageOf } from '../lib/errors';
	import {
		NoGateway,
		creditsQuery,
		refusalReasonOf,
		signOut,
	} from '../lib/gateway';
	import { m } from '../lib/paraglide/messages.js';
	import { getLocale } from '../lib/paraglide/runtime.js';

	const credits = createQuery(() => creditsQuery());
	const accountAction = new AccountAction();

	const day = (millis: number) =>
		new Date(millis).toLocaleDateString(getLocale());
</script>

<!-- From the settings, and from the plan's sheet over the editor: back
     returns there. -->
<Page name="usage" data-testid="usage-page">
	<Navbar title={m.usage_title()} backLink transparent={!theme.ios} />
	<div class="column">
		{#if credits.isPending}
			<PageLoading />
		{:else if refusalReasonOf(credits.error) === 'signedOut'}
			<Block data-testid="account-signed-out">
				<p>{m.account_signed_out()}</p>
				<AccessStep missing="sign-in" {accountAction} />
			</Block>
		{:else if credits.isError && !(credits.error instanceof NoGateway)}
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
							onClick={() => accountAction.run(signOut, m.account_try_again())}
							disabled={accountAction.busy}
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
					<AccessStep missing="plan" {accountAction} />
				</Block>
			{/if}
		{/if}
		{#if accountAction.failure}<Block><p>{accountAction.failure}</p></Block
			>{/if}
	</div>
</Page>

<style>
	/* On a wide screen, what is read is kept to a column. */
	.column {
		max-width: 640px;
		margin-inline: auto;
	}
</style>
