<script lang="ts">
	import { onMount } from 'svelte';

	import { m } from '../paraglide/messages.js';

	let { text }: { text: string } = $props();

	// A star that turns as Claude's does while it works, there and back.
	const FRAMES = ['·', '✢', '✳', '✶', '✻', '✽', '✻', '✶', '✳', '✢'];

	let frame = $state(0);
	let seconds = $state(0);

	onMount(() => {
		const began = Date.now();
		const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
		const turning = still
			? undefined
			: setInterval(() => (frame = (frame + 1) % FRAMES.length), 120);
		const counting = setInterval(
			() => (seconds = Math.floor((Date.now() - began) / 1000)),
			1000,
		);
		return () => {
			clearInterval(turning);
			clearInterval(counting);
		};
	});
</script>

<div class="working" data-testid="editor-working" role="status">
	<span class="star" aria-hidden="true">{FRAMES[frame]}</span>
	<span class="doing">{text || m.editor_thinking()}</span>
	{#if seconds > 0}<span class="seconds">{seconds} s</span>{/if}
</div>

<style>
	/* A line on the dock's ground, not a bubble: what the editor is doing
	   now, as it changes. */
	.working {
		display: flex;
		align-items: baseline;
		gap: 8px;
		padding: 4px 8px 0;
		font-size: 15px;
		color: var(--f7-text-color);
	}

	.star {
		flex: none;
		width: 1em;
		text-align: center;
		color: var(--f7-theme-color);
	}

	/* A light that passes over the words while they wait. */
	.doing {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		background: linear-gradient(
				90deg,
				var(--f7-text-color) 40%,
				var(--f7-theme-color) 50%,
				var(--f7-text-color) 60%
			)
			0 0 / 300% 100%;
		background-clip: text;
		-webkit-background-clip: text;
		color: transparent;
		animation: passing 2.4s linear infinite;
	}

	.seconds {
		flex: none;
		opacity: 0.55;
		font-variant-numeric: tabular-nums;
	}

	@keyframes passing {
		from {
			background-position: 100% 0;
		}
		to {
			background-position: 0 0;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.doing {
			animation: none;
			background: none;
			color: inherit;
		}
	}
</style>
