<script lang="ts">
	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';

	import { m } from '../../lib/paraglide/messages.js';

	let { onclose }: { onclose(): void } = $props();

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
	let lit = $state<Place>();

	onMount(() => {
		const tool = hint.parentElement!.querySelector('[data-testid="tool-tile"]');
		if (!tool) return;
		// From the hint's own corner: the page may still be sliding in.
		const measure = () => {
			const from = hint.getBoundingClientRect();
			const place = tool.getBoundingClientRect();
			lit = {
				left: place.left - from.left - ROOM_BESIDE_TOOL,
				top: place.top - from.top - ROOM_OVER_TOOL,
				width: place.width + 2 * ROOM_BESIDE_TOOL,
				height: place.height + 2 * ROOM_OVER_TOOL,
			};
		};
		const observer = new ResizeObserver(measure);
		observer.observe(hint);
		observer.observe(tool);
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

<!-- On the first tool: over all of the page, bars too, with the tool lit. -->
<div class="first-tool" bind:this={hint} transition:fade={{ duration: 200 }}>
	{#if lit}
		<button
			type="button"
			class="dim"
			style:clip-path={allBut(lit)}
			aria-label={m.ok()}
			data-testid="tool-hint-dim"
			onclick={onclose}
		></button>
		<div
			class="hint-card"
			data-testid="tool-hint"
			style:top="{lit.top + lit.height + 14}px"
			style:left="{lit.left}px"
			style:max-width="calc(100% - {2 * lit.left}px)"
			style:--arrow-left="{lit.width / 2}px"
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

	.dim {
		position: absolute;
		inset: 0;
		width: 100%;
		border: 0;
		background: rgb(0 0 0 / 55%);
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
