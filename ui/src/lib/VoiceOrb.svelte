<script lang="ts" module>
	export type OrbState =
		'connecting' | 'listening' | 'muted' | 'speaking' | 'working';
</script>

<script lang="ts">
	import { mdiMicrophone, mdiMicrophoneOff } from '@mdi/js';

	import MdiIcon from './MdiIcon.svelte';
	import type { Voice } from './voice/voice';

	/** Who is talking, as an icon that moves with their voice: a halo that
	 * swells with the person's while they are listened to, bars that move
	 * with the model's while it speaks, and a turning arc while a request
	 * runs. */
	let {
		voice,
		orbState,
		label,
	}: {
		voice: Voice | undefined;
		orbState: OrbState;
		label: string;
	} = $props();

	let orb = $state<HTMLDivElement>();

	// Straight to the style, sixty times a second, without Svelte in between.
	$effect(() => {
		const element = orb;
		const heard = voice;
		const whose = orbState === 'speaking' ? 'model' : 'person';
		if (
			!element ||
			!heard ||
			(orbState !== 'listening' && orbState !== 'speaking')
		)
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

<div
	class="orb {orbState}"
	bind:this={orb}
	role="img"
	aria-label={label}
	data-testid="editor-orb"
>
	<span class="halo"></span>
	<span class="core">
		{#if orbState === 'speaking'}
			<span class="bars" aria-hidden="true">
				<i style="--share: 0.55"></i>
				<i style="--share: 1"></i>
				<i style="--share: 0.8"></i>
				<i style="--share: 0.45"></i>
			</span>
		{:else if orbState === 'muted'}
			<MdiIcon path={mdiMicrophoneOff} />
		{:else}
			<MdiIcon path={mdiMicrophone} />
		{/if}
	</span>
</div>

<style>
	/* Drawn as the bar's other icons are, in its colour on its ground, and
	   only the halo and the bars move. */
	.orb {
		--level: 0;
		--size: 44px;
		position: relative;
		display: grid;
		place-items: center;
		width: var(--size);
		height: var(--size);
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

	/* Nobody is heard: it is still and faded. */
	.muted {
		opacity: 0.5;
	}

	.muted .halo {
		background: none;
	}

	/* Getting ready: it breathes. */
	.connecting .halo {
		animation: breathe 1.6s ease-in-out infinite;
	}

	/* A request runs: an arc turns around it. */
	.working .halo {
		background: conic-gradient(
			var(--f7-theme-color) 0 25%,
			transparent 25% 100%
		);
		mask: radial-gradient(circle, transparent 90%, #000 91%);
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
