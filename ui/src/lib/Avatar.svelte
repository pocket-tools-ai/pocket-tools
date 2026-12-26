<script lang="ts">
	import { mdiAccountCircleOutline } from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';

	import MdiIcon from './MdiIcon.svelte';
	import { identityAvatarUrlQuery } from './queries/identity';

	let { size }: { size: number } = $props();

	const avatarUrl = createQuery(() => identityAvatarUrlQuery());
</script>

{#if avatarUrl.data}
	<img
		src={avatarUrl.data}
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
