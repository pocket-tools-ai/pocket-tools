<script lang="ts" module>
	export type Talk =
		'connecting' | 'listening' | 'muted' | 'speaking' | 'working';
</script>

<script lang="ts">
	import { mdiMicrophone, mdiMicrophoneOff } from '@mdi/js';

	import MdiIcon from './MdiIcon.svelte';
	import type { Voice } from './voice/voice';

	/** Who is talking, as a circle that moves with their voice: a ring that
	 * swells with the person's while they are listened to, bars that move
	 * with the model's while it speaks, and a turning arc while a request
	 * runs. */
	let {
		voice,
		talk,
		label,
		onclick,
	}: {
		voice: Voice | undefined;
		talk: Talk;
		label: string;
		onclick: () => void;
	} = $props();

	let orb = $state<HTMLButtonElement>();

	// Straight to the style, sixty times a second, without Svelte in between.
	$effect(() => {
		const element = orb;
		const heard = voice;
		const whose = talk === 'speaking' ? 'model' : 'person';
		if (!element || !heard || (talk !== 'listening' && talk !== 'speaking'))
			return;
		if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
		let level = 0;
		let frame = requestAnimationFrame(function follow() {
			// Up fast, down slowly, so it moves like a voice and not like noise.
			const now = heard.levels()[whose];
			level = now > level ? now : level * 0.85 + now * 0.15;
			element.style.setProperty('--level', level.toFixed(3));
			frame = requestAnimationFrame(follow);
		});
		return () => {
			cancelAnimationFrame(frame);
			element.style.setProperty('--level', '0');
		};
	});
</script>

<button
	type="button"
	class="orb {talk}"
	bind:this={orb}
	{onclick}
	aria-label={label}
	data-testid="editor-orb"
>
	<span class="halo"></span>
	<span class="core">
		{#if talk === 'speaking'}
			<span class="bars" aria-hidden="true">
				<i style="--share: 0.55"></i>
				<i style="--share: 1"></i>
				<i style="--share: 0.8"></i>
				<i style="--share: 0.45"></i>
			</span>
		{:else if talk === 'muted'}
			<MdiIcon path={mdiMicrophoneOff} />
		{:else}
			<MdiIcon path={mdiMicrophone} />
		{/if}
	</span>
</button>

<style>
	.orb {
		--level: 0;
		--size: 56px;
		position: relative;
		display: grid;
		place-items: center;
		width: var(--size);
		height: var(--size);
		border: 0;
		padding: 0;
		background: none;
		color: var(--f7-theme-color);
		cursor: pointer;
		-webkit-tap-highlight-color: transparent;
	}

	.halo,
	.core {
		position: absolute;
		inset: 0;
		border-radius: 50%;
	}

	.halo {
		background: rgb(from var(--f7-theme-color) r g b / 22%);
		transform: scale(calc(1 + var(--level) * 0.55));
		transition: transform 60ms linear;
	}

	.core {
		display: grid;
		place-items: center;
		inset: 6px;
		background: var(--f7-page-bg-color, #fff);
		box-shadow: inset 0 0 0 2px var(--f7-theme-color);
	}

	/* The model speaks: the circle fills, and its bars move with it. */
	.speaking .core {
		background: var(--f7-theme-color);
		color: var(--f7-page-bg-color, #fff);
		box-shadow: none;
	}

	.bars {
		display: flex;
		align-items: center;
		gap: 3px;
		height: 24px;
	}

	.bars i {
		width: 4px;
		height: calc(5px + var(--level) * var(--share) * 19px);
		border-radius: 2px;
		background: currentColor;
		transition: height 60ms linear;
	}

	/* Nobody is heard: the circle is grey and still. */
	.muted {
		color: var(--f7-text-color, currentColor);
		opacity: 0.5;
	}

	.muted .halo {
		background: none;
	}

	.muted .core {
		box-shadow: inset 0 0 0 2px currentColor;
	}

	/* Getting ready: it breathes. */
	.connecting .halo {
		animation: breathe 1.6s ease-in-out infinite;
	}

	/* A request runs: an arc turns around the circle. */
	.working .halo {
		background: conic-gradient(
			var(--f7-theme-color) 0 25%,
			rgb(from var(--f7-theme-color) r g b / 15%) 25% 100%
		);
		mask: radial-gradient(circle, transparent 62%, #000 63%);
		animation: turn 1.1s linear infinite;
	}

	@keyframes breathe {
		50% {
			transform: scale(1.25);
			opacity: 0.5;
		}
	}

	@keyframes turn {
		to {
			transform: rotate(1turn);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.halo,
		.bars i {
			animation: none !important;
			transition: none;
		}

		.speaking .bars i {
			height: calc(5px + var(--share) * 12px);
		}
	}
</style>
