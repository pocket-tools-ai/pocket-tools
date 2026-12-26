<script lang="ts">
	import { createQueries, createQuery } from '@tanstack/svelte-query';
	import {
		BlockFooter,
		BlockTitle,
		List,
		ListItem,
		Navbar,
		Page,
		Preloader,
		Block,
		theme,
	} from 'framework7-svelte';

	import { bridgedCallTitle, namesOfGranted } from '../lib/bridged-call-title';
	import { m } from '../lib/paraglide/messages.js';
	import { toolQueries } from '../lib/queries/tools';

	// What each tool's own page says of the calls it makes, for all of them.
	const installed = createQuery(() => toolQueries.installed());
	const ofEachTool = createQueries(() => ({
		queries: (installed.data ?? []).map(tool =>
			toolQueries.bridgedCallPermissions(tool.id),
		),
	}));
	const isPending = $derived(
		installed.isPending || ofEachTool.some(query => query.isPending),
	);
	const callers = $derived(
		(installed.data ?? [])
			.map((tool, i) => ({ tool, calls: ofEachTool[i]?.data ?? [] }))
			.filter(({ calls }) => calls.length > 0),
	);
</script>

<Page name="permissions" data-testid="permissions-page">
	<Navbar title={m.bridged_calls_title()} backLink transparent={!theme.ios} />
	<div class="column">
		{#if isPending}
			<Block class="text-align-center"><Preloader /></Block>
		{:else if callers.length === 0}
			<BlockFooter data-testid="permissions-none">
				{m.permissions_none()}
			</BlockFooter>
		{:else}
			{#each callers as { tool, calls } (tool.id)}
				<BlockTitle>{tool.name}</BlockTitle>
				<List mediaList insetIos strongIos dividersIos>
					{#each calls as permissions (permissions.functionHash)}
						<ListItem
							link={`/tool/${tool.id}/calls/${permissions.functionHash}/`}
							title={bridgedCallTitle(permissions, installed.data)}
							text={namesOfGranted(permissions, installed.data)}
							data-testid="permissions-call"
						/>
					{/each}
				</List>
			{/each}
			<BlockFooter>{m.permissions_hint()}</BlockFooter>
		{/if}
	</div>
</Page>

<style>
	/* On a wide screen, what is read is kept to a column. */
	.column {
		max-width: 640px;
		margin-inline: auto;
	}
</style>
