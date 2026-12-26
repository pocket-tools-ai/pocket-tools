<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { Badge, List, ListItem } from 'framework7-svelte';

	import BridgedCallHint from './BridgedCallHint.svelte';
	import type { BridgedCallPermissions } from './bindings';
	import { bridgedCallTitle } from './bridged-call-title';
	import { m } from './paraglide/messages.js';
	import { queryClient } from './queries/client';
	import { toolQueries } from './queries/tools';

	// The tools that can answer a call, for the person to choose which may:
	// what the dialog that asks them holds.

	let {
		permissions,
		choosesOne,
		marksNew,
		chosenAtFirst,
		onChoose,
	}: {
		permissions: BridgedCallPermissions;
		choosesOne: boolean;
		marksNew: boolean;
		chosenAtFirst: string[];
		onChoose: (toolIds: string[]) => void;
	} = $props();

	// The dialog is outside the app's own components, and their context.
	const installed = createQuery(
		() => toolQueries.installed(),
		() => queryClient,
	);
	const toolOf = (toolId: string) =>
		installed.data?.find(tool => tool.id === toolId);

	// svelte-ignore state_referenced_locally
	let chosen = $state(chosenAtFirst);

	function toggle(toolId: string) {
		if (chosen.includes(toolId)) chosen = chosen.filter(id => id !== toolId);
		else chosen = choosesOne ? [toolId] : [...chosen, toolId];
		onChoose($state.snapshot(chosen));
	}
</script>

<div class="dialog-text">«{bridgedCallTitle(permissions, installed.data)}»</div>
<List dividersIos>
	{#each permissions.targets as { toolId, permission } (toolId)}
		{@const tool = toolOf(toolId)}
		<ListItem
			checkbox={!choosesOne}
			radio={choosesOne}
			name="target"
			title={tool?.name}
			checked={chosen.includes(toolId)}
			onChange={() => toggle(toolId)}
			data-testid="bridged-call-target"
		>
			{#snippet media()}
				{#if tool?.iconUrl}<img class="icon" src={tool.iconUrl} alt="" />{/if}
			{/snippet}
			{#snippet after()}
				{#if permission === null && marksNew}
					<Badge>{m.bridged_call_new()}</Badge>
				{/if}
			{/snippet}
		</ListItem>
	{/each}
</List>
<p>
	<BridgedCallHint
		{permissions}
		targetNames={chosen.map(toolId => toolOf(toolId)?.name ?? '')}
	/>
</p>

<style>
	p {
		margin: 0;
		font-size: 13px;
		opacity: 0.7;
	}

	.icon {
		width: 28px;
		height: 28px;
		border-radius: 7px;
	}
</style>
