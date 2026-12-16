<script lang="ts">
	// How many change requests wait for the tool's author, on its icon.
	import { createQuery } from '@tanstack/svelte-query';

	import { toolQueries } from './queries/tools';

	let { toolId }: { toolId: string } = $props();

	const requests = createQuery(() => toolQueries.changeRequests(toolId));
	const waiting = $derived(requests.data?.waiting.length ?? 0);
</script>

{#if waiting > 0}
	<span class="badge color-red" data-testid="tool-tile-badge">{waiting}</span>
{/if}

<style>
	.badge {
		position: absolute;
		top: -6px;
		right: -6px;
	}
</style>
