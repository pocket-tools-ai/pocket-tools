<script lang="ts">
	import { createQueries, createQuery } from '@tanstack/svelte-query';
	import {
		Block,
		BlockFooter,
		List,
		ListItem,
		Navbar,
		Page,
		Preloader,
		theme,
	} from 'framework7-svelte';

	import PermissionSwitch from '../lib/PermissionSwitch.svelte';
	import type { BridgedCallPermissions } from '../lib/bindings';
	import { commands } from '../lib/bindings';
	import { doneOrAlert } from '../lib/dialogs';
	import { m } from '../lib/paraglide/messages.js';
	import { mutate } from '../lib/queries/client';
	import { toolQueries } from '../lib/queries/tools';

	// The person's profile is what the identity tool answers: which of their
	// tools may ask it. What tools ask of each other is on each tool's page.
	const installed = createQuery(() => toolQueries.installed());
	const identityToolId = $derived(
		installed.data?.find(tool => tool.isIdentityTool)?.id,
	);
	const others = $derived(
		(installed.data ?? []).filter(tool => !tool.isIdentityTool),
	);
	const ofEachTool = createQueries(() => ({
		queries: others.map(tool => toolQueries.bridgedCallPermissions(tool.id)),
	}));
	const isPending = $derived(
		installed.isPending || ofEachTool.some(query => query.isPending),
	);
	const askers = $derived(
		others.flatMap((tool, i) => {
			const call = (ofEachTool[i]?.data ?? []).find(permissions =>
				permissions.targets.some(({ toolId }) => toolId === identityToolId),
			);
			return call ? [{ tool, call }] : [];
		}),
	);

	const isLetSee = (call: BridgedCallPermissions) =>
		call.targets.some(
			({ toolId, permission }) =>
				toolId === identityToolId && permission === 'granted',
		);

	/** Only the profile changes: whatever else the call is let reach stays. */
	function saveLetSee(call: BridgedCallPermissions, isLet: boolean) {
		const granted = call.targets
			.filter(
				({ toolId, permission }) =>
					toolId !== identityToolId && permission === 'granted',
			)
			.map(({ toolId }) => toolId);
		if (isLet && identityToolId) granted.push(identityToolId);
		// Those not decided yet stay so: they are asked about when called.
		const denied = call.targets
			.filter(
				({ toolId, permission }) =>
					permission !== null || toolId === identityToolId,
			)
			.map(({ toolId }) => toolId)
			.filter(id => !granted.includes(id));
		return doneOrAlert(m.permission_save_failed(), () =>
			mutate(
				commands.setBridgedCallPermissions(
					call.caller,
					call.functionHash,
					granted,
					denied,
				),
			),
		);
	}
</script>

<Page name="permissions" data-testid="permissions-page">
	<Navbar
		title={m.profile_permissions_title()}
		backLink
		transparent={!theme.ios}
	/>
	<div class="column">
		{#if isPending}
			<Block class="text-align-center"><Preloader /></Block>
		{:else if askers.length === 0}
			<BlockFooter data-testid="permissions-none">
				{m.profile_permissions_none()}
			</BlockFooter>
		{:else}
			<List mediaList insetIos strongIos dividersIos>
				{#each askers as { tool, call } (tool.id)}
					<ListItem title={tool.name} data-testid="permissions-tool">
						{#snippet media()}
							{#if tool.iconUrl}<img
									class="icon"
									src={tool.iconUrl}
									alt=""
								/>{/if}
						{/snippet}
						{#snippet after()}
							<PermissionSwitch
								isGranted={isLetSee(call)}
								save={isLet => saveLetSee(call, isLet)}
							/>
						{/snippet}
					</ListItem>
				{/each}
			</List>
		{/if}
	</div>
</Page>

<style>
	/* On a wide screen, what is read is kept to a column. */
	.column {
		max-width: 640px;
		margin-inline: auto;
	}

	.icon {
		width: 40px;
		height: 40px;
		border-radius: 10px;
	}
</style>
