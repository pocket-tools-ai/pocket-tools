<script lang="ts">
	import { mdiAccountCircleOutline } from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';

	import MdiIcon from './MdiIcon.svelte';
	import { identityQuery } from './queries/identity';

	let { size }: { size: number } = $props();

	const identity = createQuery(() => identityQuery());
</script>

{#if identity.data?.avatarUrl}
	<img
		src={identity.data.avatarUrl}
		alt=""
		width={size}
		height={size}
		data-testid="avatar"
	/>
{:else}
	<MdiIcon path={mdiAccountCircleOutline} {size} />
{/if}

<style>
	img {
		display: block;
		border-radius: 50%;
		object-fit: cover;
	}
</style>
