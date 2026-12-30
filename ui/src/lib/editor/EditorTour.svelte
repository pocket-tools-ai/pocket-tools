<script lang="ts">
	import { Button } from 'framework7-svelte';
	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';

	import { m } from '../paraglide/messages.js';

	let { onend }: { onend(): void } = $props();

	interface Stop {
		/** The button it is about. The greeting is about none. */
		button?: string;
		text: () => string;
	}

	const STOPS: Stop[] = [
		{ text: m.editor_tour_greeting },
		{ button: 'editor-quit', text: m.editor_tour_quit },
		{ button: 'editor-pause', text: m.editor_tour_pause },
		{ button: 'editor-end-talk', text: m.editor_tour_type },
		{ button: 'editor-hand-in', text: m.editor_tour_save },
	];

	const ROOM_ROUND_BUTTON = 6;
	const SCREEN_MARGIN = 16;
	const MAX_BUBBLE_WIDTH = 340;

	let tour = $state<HTMLElement>()!;
	let at = $state(0);
	const stop = $derived(STOPS[at]);
	const isLast = $derived(at === STOPS.length - 1);

	interface Place {
		left: number;
		top: number;
		width: number;
		height: number;
	}
	let screen = $state({ width: 0, height: 0 });
	let lit = $state<Place>();

	// From the tour's own corner: the page may still be sliding in.
	function measure() {
		const from = tour.getBoundingClientRect();
		screen = { width: from.width, height: from.height };
		const button =
			stop.button &&
			tour.parentElement?.querySelector(`[data-testid="${stop.button}"]`);
		if (!button) return void (lit = undefined);
		const place = button.getBoundingClientRect();
		lit = {
			left: place.left - from.left - ROOM_ROUND_BUTTON,
			top: place.top - from.top - ROOM_ROUND_BUTTON,
			width: place.width + 2 * ROOM_ROUND_BUTTON,
			height: place.height + 2 * ROOM_ROUND_BUTTON,
		};
	}

	$effect(measure);
	onMount(() => {
		const observer = new ResizeObserver(measure);
		observer.observe(tour);
		return () => observer.disconnect();
	});

	const bubble = $derived.by(() => {
		const width = Math.min(MAX_BUBBLE_WIDTH, screen.width - 2 * SCREEN_MARGIN);
		if (!lit) return { width, left: (screen.width - width) / 2 };
		const middle = lit.left + lit.width / 2;
		const left = Math.min(
			Math.max(middle - width / 2, SCREEN_MARGIN),
			screen.width - width - SCREEN_MARGIN,
		);
		return {
			width,
			left,
			bottom: screen.height - lit.top + 20,
			arrow: middle - left,
		};
	});

	function goOn() {
		if (isLast) onend();
		else at += 1;
	}
</script>

<!-- The first time in the editor, before it begins to listen: over the editor
     itself, one button after the other. -->
<div
	class="tour"
	bind:this={tour}
	role="dialog"
	aria-modal="true"
	aria-labelledby="editor-tour-text"
	data-testid="editor-tour"
	out:fade={{ duration: 200 }}
>
	<div
		class="light"
		style:left="{lit?.left ?? 0}px"
		style:top="{lit?.top ?? 0}px"
		style:width="{lit?.width ?? 0}px"
		style:height="{lit?.height ?? 0}px"
	>
		{#if lit}<span class="next-step-halo button-halo"></span>{/if}
	</div>

	<div
		class="bubble"
		class:centred={!lit}
		style:width="{bubble.width}px"
		style:left="{bubble.left}px"
		style:bottom={bubble.bottom === undefined
			? undefined
			: `${bubble.bottom}px`}
		style:--arrow-left="{bubble.arrow ?? 0}px"
	>
		<p id="editor-tour-text" aria-live="polite">{stop.text()}</p>
		<div class="row">
			<span class="count">{at + 1}/{STOPS.length}</span>
			<Button fill round onClick={goOn} data-testid="editor-tour-next">
				{isLast ? m.editor_tour_start() : m.welcome_next()}
			</Button>
		</div>
	</div>
</div>

<style>
	/* Over all of the editor, so no tap reaches it meanwhile. */
	.tour {
		position: absolute;
		inset: 0;
		z-index: 10;
		overflow: hidden;
	}

	/* Its shadow darkens everything but the button. */
	.light {
		position: absolute;
		border-radius: 40px;
		box-shadow: 0 0 0 200vmax rgb(0 0 0 / 45%);
	}

	.button-halo {
		inset: 0;
		border-color: #fff;
		border-radius: inherit;
	}

	.bubble {
		position: absolute;
		box-sizing: border-box;
		padding: 18px 18px 14px;
		border-radius: 20px;
		background: var(--f7-page-bg-color);
		color: var(--f7-text-color);
	}

	.bubble.centred {
		top: 50%;
		transform: translateY(-50%);
	}

	.bubble:not(.centred)::after {
		content: '';
		position: absolute;
		left: var(--arrow-left);
		bottom: -8px;
		width: 18px;
		height: 18px;
		border-radius: 3px;
		background: inherit;
		transform: translateX(-50%) rotate(45deg);
	}

	p {
		margin: 0;
		font-size: 18px;
		line-height: 1.4;
	}

	.row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-top: 14px;
	}

	.row > :global(.button) {
		width: auto;
		min-width: 112px;
	}

	.count {
		font-size: 14px;
		opacity: 0.7;
	}
</style>
