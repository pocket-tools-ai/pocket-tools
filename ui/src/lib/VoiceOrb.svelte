<script lang="ts" module>
	export type OrbState = 'connecting' | 'listening' | 'paused' | 'speaking';
</script>

<script lang="ts">
	import { mdiMicrophone, mdiPause } from '@mdi/js';

	import MdiIcon from './MdiIcon.svelte';
	import type { Voice } from './voice/voice';

	let {
		voice,
		orbState,
	}: {
		voice: Voice | undefined;
		orbState: OrbState;
	} = $props();

	let orb = $state<HTMLDivElement>();

	// Straight to the style: this is too often to go through Svelte.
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
			// Up fast and down slowly, like a voice.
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

<div class="orb {orbState}" bind:this={orb} aria-hidden="true">
	<span class="halo"></span>
	<span class="core">
		{#if orbState === 'listening' || orbState === 'speaking'}
			<MdiIcon path={mdiPause} />
		{:else}
			<MdiIcon path={mdiMicrophone} />
		{/if}
	</span>
</div>

<style>
	.orb {
		--level: 0;
		--size: 44px;
		position: relative;
		display: grid;
		flex: none;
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
		transform: scale(calc(1 + var(--level) * 0.3));
		transition: transform 60ms linear;
	}

	.core {
		display: flex;
		align-items: center;
		justify-content: center;
		inset: 0;
	}

	.core :global(svg) {
		flex: none;
		width: 22px;
		height: 22px;
	}

	/* Apart from the person's at a glance. */
	.speaking .halo {
		background: rgb(from var(--f7-theme-color) r g b / 55%);
	}

	/* With no halo to make room for, only its icon. */
	.paused {
		--size: 22px;
	}

	.paused .halo {
		background: none;
	}

	.connecting .halo {
		animation: breathe 1.6s ease-in-out infinite;
	}

	@keyframes breathe {
		50% {
			transform: scale(1.25);
			opacity: 0.5;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.halo {
			animation: none !important;
			transition: none;
		}
	}
</style>
