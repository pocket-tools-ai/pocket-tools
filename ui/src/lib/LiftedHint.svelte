<script lang="ts">
	import type { Snippet } from 'svelte';
	import { fade } from 'svelte/transition';

	let {
		about,
		corner = Infinity,
		copy,
		onclose,
		card,
		cardTestId,
	}: {
		/** The test id of what it is about, on the same page. With none, it is
		 * about all of the page, and in its middle. */
		about?: string;
		/** How round what it is about is: as round as can be if not said. */
		corner?: number;
		/** Shown in the place of what it is about, for what has no ground of its
		 * own and would be unreadable in the shade. */
		copy?: Snippet;
		/** On a tap in the shade. Without it nothing on the page takes taps, not
		 * even what it is about. */
		onclose?: () => void;
		card: Snippet;
		cardTestId?: string;
	} = $props();

	const SCREEN_MARGIN = 12;
	const ROOM_FOR_ARROW = 20;

	interface Place {
		left: number;
		top: number;
		width: number;
		height: number;
	}

	let hint = $state<HTMLElement>()!;
	let screen = $state({ width: 0, height: 0 });
	let place = $state<Place>();
	let isMeasured = $state(false);
	let cardWidth = $state(0);

	$effect(() => {
		const lifted =
			about && hint.closest('.page')?.querySelector(`[data-testid="${about}"]`);
		// From the hint's own corner: the page may still be sliding in.
		const measure = () => {
			const from = hint.getBoundingClientRect();
			screen = { width: from.width, height: from.height };
			const on = lifted ? lifted.getBoundingClientRect() : undefined;
			place = on && {
				left: on.left - from.left,
				top: on.top - from.top,
				width: on.width,
				height: on.height,
			};
			isMeasured = true;
		};
		measure();
		const observer = new ResizeObserver(measure);
		observer.observe(hint);
		if (lifted) observer.observe(lifted);
		return () => observer.disconnect();
	});

	const middle = $derived(
		place
			? { x: place.left + place.width / 2, y: place.top + place.height / 2 }
			: { x: screen.width / 2, y: screen.height / 2 },
	);
	const roundness = $derived(
		place ? Math.min(corner, place.width / 2, place.height / 2) : 0,
	);
	const allButPlace = $derived(place && allBut(place, roundness));

	const cardLeft = $derived(
		Math.max(
			SCREEN_MARGIN,
			Math.min(
				middle.x - cardWidth / 2,
				screen.width - cardWidth - SCREEN_MARGIN,
			),
		),
	);
	const cardSide = $derived(
		!place ? 'over' : middle.y < screen.height / 2 ? 'below' : 'above',
	);

	function allBut({ left, top, width, height }: Place, radius: number) {
		const turn = (x: number, y: number) =>
			`a${radius} ${radius} 0 0 1 ${x * radius} ${y * radius}`;
		const across = width - 2 * radius;
		const down = height - 2 * radius;
		return `M0 0H9999V9999H0ZM${left + radius} ${top}h${across}${turn(1, 1)}v${down}${turn(-1, 1)}h${-across}${turn(-1, -1)}v${-down}${turn(1, -1)}Z`;
	}

	// A mask, and not a clip: Chrome leaves unpainted blocks where it clips
	// something that blurs what is behind it.
	const shadeMask = $derived(
		allButPlace &&
			!copy &&
			`url("data:image/svg+xml,${encodeURIComponent(
				`<svg xmlns="http://www.w3.org/2000/svg" width="${screen.width}" height="${screen.height}"><path fill-rule="evenodd" d="${allButPlace}"/></svg>`,
			)}")`,
	);
</script>

<!-- What the app explains once: what it is about shows lifted over the page,
     bars too, all of which falls into the shade. Each part fades by itself:
     inside something that fades, the shade would not blur until the end. -->
<div class="lifted-hint" bind:this={hint}>
	{#if isMeasured}
		<div
			class="shade"
			style:mask-image={shadeMask || undefined}
			style:-webkit-mask-image={shadeMask || undefined}
			style:--middle-x="{middle.x}px"
			style:--middle-y="{middle.y}px"
			transition:fade|global={{ duration: 200 }}
		></div>
		{#if onclose}
			<!-- For the finger alone: what it is about says the rest. -->
			<div
				class="takes-taps"
				style:clip-path={allButPlace && `path(evenodd, "${allButPlace}")`}
				role="presentation"
				data-testid="hint-shade"
				onclick={onclose}
			></div>
		{:else}
			<div class="takes-taps"></div>
		{/if}
		{#if place}
			<div
				class="lifted"
				class:shadowed={!copy}
				aria-hidden="true"
				style:left="{place.left}px"
				style:top="{place.top}px"
				style:width="{place.width}px"
				style:height="{place.height}px"
				style:border-radius="{roundness}px"
			>
				{@render copy?.()}
			</div>
		{/if}
		<div
			class="hint-card {cardSide}"
			data-testid={cardTestId}
			bind:offsetWidth={cardWidth}
			style:left="{cardLeft}px"
			style:max-width="{screen.width - 2 * SCREEN_MARGIN}px"
			style:top={place && cardSide === 'below'
				? `${place.top + place.height + ROOM_FOR_ARROW}px`
				: undefined}
			style:bottom={place && cardSide === 'above'
				? `${screen.height - place.top + ROOM_FOR_ARROW}px`
				: undefined}
			style:--arrow-left="{middle.x - cardLeft}px"
			transition:fade|global={{ duration: 200 }}
		>
			{@render card()}
		</div>
	{/if}
</div>

<style>
	/* Over a page's floating button, which is over its bars. */
	.lifted-hint {
		position: absolute;
		inset: 0;
		z-index: 1600;
		overflow: hidden;
		pointer-events: none;
	}

	/* Deeper the further from the middle, too slowly for an edge to be seen. */
	.shade {
		position: absolute;
		inset: 0;
		background: radial-gradient(
			circle at var(--middle-x) var(--middle-y),
			rgb(14 17 38 / 52%),
			rgb(14 17 38 / 60%) 160px,
			rgb(14 17 38 / 72%) 520px
		);
		-webkit-backdrop-filter: blur(6px);
		backdrop-filter: blur(6px);
	}

	.takes-taps {
		position: absolute;
		inset: 0;
		pointer-events: auto;
	}

	.lifted {
		position: absolute;
	}

	.lifted.shadowed {
		box-shadow: 0 6px 24px rgb(0 0 0 / 35%);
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
		pointer-events: auto;
	}

	:global(.dark) .hint-card {
		background: #2c2c2e;
	}

	:global(.md.dark) .hint-card {
		background: var(--f7-md-surface-5);
	}

	.hint-card.over {
		top: 50%;
		transform: translateY(-50%);
	}

	.hint-card:not(.over)::before {
		content: '';
		position: absolute;
		left: calc(var(--arrow-left) - 8px);
		width: 16px;
		height: 16px;
		border-radius: 3px;
		background: inherit;
		transform: rotate(45deg);
	}

	.hint-card.below::before {
		top: -6px;
	}

	.hint-card.above::before {
		bottom: -6px;
	}

	.hint-card :global(p) {
		margin: 0;
	}
</style>
