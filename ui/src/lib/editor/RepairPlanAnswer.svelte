<script lang="ts">
	import { Button } from 'framework7-svelte';
	import { onMount } from 'svelte';

	import { m } from '../paraglide/messages.js';
	import type { Conversation } from './conversation.svelte';

	let {
		conversation,
		ondecline,
	}: { conversation: Conversation; ondecline: () => void } = $props();

	// A long plan would leave them under the bar.
	let answer = $state<HTMLElement>();
	onMount(() => answer?.scrollIntoView({ block: 'nearest' }));
</script>

<div class="answer" bind:this={answer}>
	{#if conversation.repairPlan === 'proposed'}
		<Button
			fill
			round
			onClick={() => conversation.acceptRepairPlan()}
			data-testid="repair-plan-accept"
		>
			{m.repair_plan_accept()}
		</Button>
		<Button tonal round onClick={ondecline} data-testid="repair-plan-decline">
			{m.repair_plan_decline()}
		</Button>
	{:else}
		<Button
			tonal
			round
			onClick={() => conversation.proposeRepairPlan()}
			data-testid="repair-plan-retry"
		>
			{m.repair_plan_retry()}
		</Button>
	{/if}
</div>

<style>
	.answer {
		flex-shrink: 0;
		display: flex;
		gap: 8px;
		padding: 12px 8px 8px;
	}

	.answer :global(.button) {
		width: auto;
	}
</style>
