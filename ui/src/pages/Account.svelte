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
	import { Attempts, done } from '../lib/attempts.svelte';
	import { messageOf } from '../lib/errors';
	import { NoGateway, creditsQuery, refusedOf, signOut } from '../lib/gateway';
	import { m } from '../lib/paraglide/messages.js';
	import { getLocale } from '../lib/paraglide/runtime.js';
	import { identityQuery } from '../lib/queries/identity';
	import { toolQueries } from '../lib/queries/tools';
	import { showTool } from '../lib/show-tool';

	const credits = createQuery(() => creditsQuery());
	const attempts = new Attempts();
	const identity = createQuery(() => identityQuery());
	const installed = createQuery(() => toolQueries.installed());
	const identityTool = $derived(
		installed.data?.find(({ isIdentityTool }) => isIdentityTool),
	);

	const day = (millis: number) =>
		new Date(millis).toLocaleDateString(getLocale());
</script>

<Page name="account" data-testid="account-page">
	<Navbar title={m.account_title()} backLink transparent={!theme.ios} />

	<!-- Also when who they are can't be read: it is the only way to say it again. -->
	{#if identityTool}
		<List insetIos strongIos mediaList>
			<ListItem
				link="#"
				title={identity.data?.name || identityTool.name}
				subtitle={m.account_identity()}
				data-testid="account-identity"
				onClick={() => showTool(identityTool.id)}
			>
				{#snippet media()}<Avatar size={48} />{/snippet}
			</ListItem>
		</List>
	{/if}

	{#if credits.isPending}
		<Block class="text-align-center"><Preloader /></Block>
	{:else if refusedOf(credits.error) === 'signedOut'}
		<Block data-testid="account-signed-out">
			<p>{m.account_signed_out()}</p>
			<AccessStep step="sign-in" {attempts} />
		</Block>
	{:else if credits.error instanceof NoGateway}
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
							attempts.attempt(done(signOut), m.account_try_again())}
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
				<AccessStep step="plan" {attempts} />
			</Block>
		{/if}
	{/if}
	{#if attempts.failure}<Block><p>{attempts.failure}</p></Block>{/if}
</Page>
