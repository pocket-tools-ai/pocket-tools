<script lang="ts">
	// Who the person is, as their identity tool says, and what their plan at
	// the agent gateway has left: the gateway says, and refuses whoever is not
	// signed in. It keeps no email or name, and is told none.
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
		theme,
	} from 'framework7-svelte';

	import AccessStep from '../lib/AccessStep.svelte';
	import Avatar from '../lib/Avatar.svelte';
	import { AccountAction, trueOnceDone } from '../lib/account-action.svelte';
	import { messageOf } from '../lib/errors';
	import { NoGateway, creditsQuery, refusedOf, signOut } from '../lib/gateway';
	import { m } from '../lib/paraglide/messages.js';
	import { getLocale } from '../lib/paraglide/runtime.js';
	import {
		identityNameQuery,
		identityPermissionsQuery,
	} from '../lib/queries/identity';

	const credits = createQuery(() => creditsQuery());
	const accountAction = new AccountAction();
	const identityName = createQuery(() => identityNameQuery());
	const permissions = createQuery(() => identityPermissionsQuery());
	const toolsThatSeeIt = $derived(
		permissions.data?.filter(({ permission }) => permission === 'granted'),
	);

	const day = (millis: number) =>
		new Date(millis).toLocaleDateString(getLocale());
</script>

<Page name="account" data-testid="account-page">
	<Navbar title={m.account_title()} backLink transparent={!theme.ios} />

	<List insetIos strongIos mediaList>
		<ListItem
			link="/identity/"
			title={identityName.data || m.identity_title()}
			subtitle={identityName.data ? m.identity_title() : undefined}
			data-testid="account-identity"
		>
			{#snippet media()}<Avatar size={48} />{/snippet}
		</ListItem>
	</List>
	{#if permissions.data?.length}
		<List insetIos strongIos>
			<ListItem
				link="/identity/permissions/"
				title={m.identity_seen_by()}
				after={String(toolsThatSeeIt?.length)}
				data-testid="account-identity-permissions"
			/>
		</List>
	{/if}

	{#if credits.isPending}
		<Block class="text-align-center"><Preloader /></Block>
	{:else if refusedOf(credits.error) === 'signedOut'}
		<Block data-testid="account-signed-out">
			<p>{m.account_signed_out()}</p>
			<AccessStep step="sign-in" {accountAction} />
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
						onClick={() =>
							accountAction.run(trueOnceDone(signOut), m.account_try_again())}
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
				<AccessStep step="plan" {accountAction} />
			</Block>
		{/if}
	{/if}
	{#if accountAction.failure}<Block><p>{accountAction.failure}</p></Block>{/if}
</Page>
