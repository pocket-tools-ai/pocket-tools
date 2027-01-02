<script lang="ts">
	import { mdiAccount } from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';

	import MdiIcon from './MdiIcon.svelte';
	import { identityQueries } from './queries/identity';
	import { toolQueries } from './queries/tools';

	// Their own is at hand before they say it in the tool.
	let { avatar, isMe = false }: { avatar: string | null; isMe?: boolean } =
		$props();

	const mine = createQuery(() => ({
		...identityQueries.avatarUrl(),
		enabled: isMe,
	}));
	const theirs = createQuery(() => ({
		...toolQueries.authorAvatarUrl(avatar ?? ''),
		enabled: !isMe && !!avatar,
	}));
	const shown = $derived(isMe ? mine.data : theirs.data);
</script>

<span class="avatar">
	{#if shown}
		<img src={shown} alt="" data-testid="author-avatar" />
	{:else}
		<MdiIcon path={mdiAccount} size={26} />
	{/if}
</span>

<style>
	.avatar {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		border-radius: 50%;
		overflow: hidden;
		color: var(--f7-theme-color);
		background: rgba(var(--f7-theme-color-rgb), 0.14);
	}

	.avatar img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
</style>
