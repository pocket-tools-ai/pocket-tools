<script lang="ts">
	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';

	import { m } from '../../lib/paraglide/messages.js';
	import type { Tool } from '../../lib/queries/tools';

	let { tool, onclose }: { tool: Tool; onclose(): void } = $props();

	const ROOM_BESIDE_TOOL = 4;
	const ROOM_OVER_TOOL = 10;
	const CORNER = 22;

	interface Place {
		left: number;
		top: number;
		width: number;
		height: number;
	}

	let hint = $state<HTMLElement>()!;
	let toolPlace = $state<Place>();

	onMount(() => {
		const tile = hint.parentElement!.querySelector('[data-testid="tool-tile"]');
		if (!tile) return;
		// From the hint's own corner: the page may still be sliding in.
		const measure = () => {
			const from = hint.getBoundingClientRect();
			const place = tile.getBoundingClientRect();
			toolPlace = {
				left: place.left - from.left - ROOM_BESIDE_TOOL,
				top: place.top - from.top - ROOM_OVER_TOOL,
				width: place.width + 2 * ROOM_BESIDE_TOOL,
				height: place.height + 2 * ROOM_OVER_TOOL,
			};
		};
		const observer = new ResizeObserver(measure);
		observer.observe(hint);
		observer.observe(tile);
		return () => observer.disconnect();
	});

	/** All of the screen but the tool, which so still takes its own taps. */
	function allBut({ left, top, width, height }: Place) {
		const corner = (x: number, y: number) =>
			`a${CORNER} ${CORNER} 0 0 1 ${x * CORNER} ${y * CORNER}`;
		const across = width - 2 * CORNER;
		const down = height - 2 * CORNER;
		return `path(evenodd, "M0 0H9999V9999H0Z M${left + CORNER} ${top}h${across}${corner(1, 1)}v${down}${corner(-1, 1)}h${-across}${corner(-1, -1)}v${-down}${corner(1, -1)}Z")`;
	}
</script>

<!-- On the first tool: it shows lifted over the page, bars too, all of which
     falls into the shade. -->
<div class="first-tool" bind:this={hint} transition:fade={{ duration: 200 }}>
	{#if toolPlace}
		<div
			class="dim"
			style:--tool-x="{toolPlace.left + toolPlace.width / 2}px"
			style:--tool-y="{toolPlace.top + toolPlace.height / 2}px"
		></div>
		<button
			type="button"
			class="all-but-tool"
			style:clip-path={allBut(toolPlace)}
			aria-label={m.ok()}
			data-testid="tool-hint-dim"
			onclick={onclose}
		></button>
		<div
			class="lifted-tool"
			aria-hidden="true"
			style:left="{toolPlace.left}px"
			style:top="{toolPlace.top + ROOM_OVER_TOOL}px"
			style:width="{toolPlace.width}px"
		>
			{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
			<span>{tool.name}</span>
		</div>
		<div
			class="hint-card"
			data-testid="tool-hint"
			style:top="{toolPlace.top + toolPlace.height + 14}px"
			style:left="{toolPlace.left}px"
			style:max-width="calc(100% - {2 * toolPlace.left}px)"
			style:--arrow-left="{toolPlace.width / 2}px"
		>
			<p><b>{m.tool_hint_tap()}</b> {m.tool_hint_tap_opens()}</p>
			<p><b>{m.tool_hint_hold()}</b> {m.tool_hint_hold_offers()}</p>
		</div>
	{/if}
</div>

<style>
	/* Over the button that makes a tool, which is over the bars. */
	.first-tool {
		position: absolute;
		inset: 0;
		z-index: 1600;
		overflow: hidden;
		pointer-events: none;
	}

	/* Deeper the further from the tool, too slowly for an edge to be seen. */
	.dim {
		position: absolute;
		inset: 0;
		background: radial-gradient(
			circle at var(--tool-x) var(--tool-y),
			rgb(14 17 38 / 52%),
			rgb(14 17 38 / 60%) 160px,
			rgb(14 17 38 / 72%) 520px
		);
		-webkit-backdrop-filter: blur(6px);
		backdrop-filter: blur(6px);
	}

	/* As the tool shows in the launcher, in the colours of the shade. */
	.lifted-tool {
		position: absolute;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 6px;
		color: #fff;
		font-size: 12px;
	}

	.lifted-tool img {
		width: 64px;
		height: 64px;
		border-radius: 16px;
		box-shadow: 0 6px 24px rgb(0 0 0 / 35%);
	}

	.lifted-tool span {
		max-width: 84px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.all-but-tool {
		position: absolute;
		inset: 0;
		width: 100%;
		border: 0;
		background: none;
		pointer-events: auto;
	}

	.hint-card {
		position: absolute;
		box-sizing: border-box;
		width: max-content;
		padding: 14px 18px;
		border-radius: 16px;
		background: #fff;
		color: var(--f7-text-color);
		font-size: 16px;
		line-height: 1.35;
	}

	:global(.dark) .hint-card {
		background: #2c2c2e;
	}

	:global(.md.dark) .hint-card {
		background: var(--f7-md-surface-5);
	}

	.hint-card::before {
		content: '';
		position: absolute;
		top: -6px;
		left: calc(var(--arrow-left) - 8px);
		width: 16px;
		height: 16px;
		border-radius: 3px;
		background: inherit;
		transform: rotate(45deg);
	}

	p {
		margin: 0;
	}

	p + p {
		margin-top: 8px;
	}
</style>
